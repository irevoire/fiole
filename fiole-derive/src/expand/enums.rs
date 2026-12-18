//! The impls of `#[derive(Fiole)]` on an enum.

mod parts;

use std::collections::HashMap;

use convert_case::Casing;
use proc_macro2::TokenStream;
use quote::{ToTokens, format_ident, quote};
use syn::{DataEnum, DeriveInput, Expr, Ident, LitStr, Type};

use super::{Field, MAX_FIELDS, WholeSpan};
use crate::attrs::{self, EnumContainer, RenameAll, VariantAttrs};

/// The most variants an enum can have without its own error.
/// Afterward the user must specify their own custom error type.
const MAX_VARIANTS: usize = 32;

/// A variant of the enum, the tag it's written with, then its fields.
struct Variant<'a> {
    ident: &'a Ident,
    /// What its tag is.
    tag: Tag<'a>,
    fields: Vec<Field>,
    /// The codec of the values of its part.
    /// It's `None` when the enum is only a codec.
    value: Option<Type>,
}

/// The tag of a variant. The tag codec writes it before the fields.
enum Tag<'a> {
    /// The variant is tagged by its discriminant.
    Discriminant(&'a Expr),
    /// The variant is tagged by its name.
    /// The span is the one of its `rename`, or of the variant.
    Name(LitStr),
}

impl Tag<'_> {
    /// Returns the tag we should use but give it the right span in case it causes
    /// an error.
    fn item(&self) -> TokenStream {
        let item = match self {
            Tag::Discriminant(discriminant) => quote!(&(#discriminant)),
            Tag::Name(name) => quote!(#name),
        };
        WholeSpan::of(self).respan(item)
    }

    /// Generate a check to see whether a `tag`, matches our.
    fn matches(&self) -> TokenStream {
        let matches = match self {
            Tag::Discriminant(discriminant) => quote!(tag == (#discriminant)),
            Tag::Name(name) => {
                quote!(::core::borrow::Borrow::<str>::borrow(&tag) == #name)
            }
        };
        WholeSpan::of(self).respan(matches)
    }
}

impl ToTokens for Tag<'_> {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        match self {
            Tag::Discriminant(discriminant) => discriminant.to_tokens(tokens),
            Tag::Name(name) => name.to_tokens(tokens),
        }
    }
}

impl Variant<'_> {
    /// Express the variant with every fields named after the following pattern:
    /// `_fiole_field_{index}`, that way we're sure we never have conflict and don't
    /// have to handle the user defined name.
    ///
    /// In the end the whole generated code will looks like that;
    /// `Enum::Users { 0: __fiole_field_0 }`.
    /// And this form can be used in multiple places to either:
    /// - match on the variant, in a match statement, a `if let` or even a `let else`
    /// - create the variant (a return, a let, anything)
    fn with_vars(&self, enum_ident: &Ident) -> TokenStream {
        let ident = self.ident;
        let members = self.fields.iter().map(|Field { member, .. }| member);
        let vars = vars(&self.fields);
        quote!(#enum_ident::#ident { #(#members: #vars),* })
    }
}

/// The variables the fields are bound to.
fn vars(fields: &[Field]) -> Vec<Ident> {
    (0..fields.len())
        .map(|index| format_ident!("__fiole_field_{index}"))
        .collect()
}

pub fn codec(input: &DeriveInput, data: &DataEnum) -> syn::Result<TokenStream> {
    let EnumContainer {
        tag,
        error,
        rename_all,
    } = attrs::enum_container(&input.attrs)?;
    if data.variants.is_empty() {
        return Err(syn::Error::new_spanned(
            &input.ident,
            "empty enums are not allowed",
        ));
    }
    if error.is_none() && data.variants.len() > MAX_VARIANTS {
        return Err(syn::Error::new_spanned(
            &input.ident,
            format!(
                "can't handle enums of more than {MAX_VARIANTS} variants. \
                 Consider splitting the enum or providing your own error type, \
                 like `#[fiole(error = MyError)]`"
            ),
        ));
    }
    if let Some(RenameAll { span, .. }) = &rename_all
        && tag.is_none()
    {
        return Err(syn::Error::new(
            *span,
            "an enum tagged by name must specify how its names are written. \
             For example you can add `tag = Terminated<Str>` to write each name followed by `\\0`. \
             Or you could add `tag = SizedCodec<Str>` to write the length of each name before it instead",
        ));
    }
    let mut variants = Vec::new();
    // We're collecting the names of each variant, to check for collisions
    let mut names = HashMap::new();
    for (position, variant) in data.variants.iter().enumerate() {
        let VariantAttrs { value, rename } = attrs::variant(variant)?;
        let tag = match &rename_all {
            None => discriminant(variant, rename.as_ref(), position)?,
            Some(RenameAll { case, .. }) => {
                let name = rename.unwrap_or_else(|| {
                    let name = variant.ident.to_string().to_case(*case);
                    LitStr::new(&name, variant.ident.span())
                });
                if let Some(first) = names.insert(name.value(), &variant.ident) {
                    return Err(syn::Error::new_spanned(
                        &name,
                        format!(
                            "the name \"{}\" is already the one of `{first}`",
                            name.value()
                        ),
                    ));
                }
                Tag::Name(name)
            }
        };
        if let Some(field) = variant.fields.iter().nth(MAX_FIELDS) {
            return Err(syn::Error::new_spanned(
                field,
                format!(
                    "a variant of an enum deriving `Fiole` can have at most {MAX_FIELDS} fields. \
                     Consider splitting your fields in two or more structs."
                ),
            ));
        }
        let fields = variant
            .fields
            .iter()
            .enumerate()
            .map(|(index, field)| Field::new(index, field))
            .collect::<syn::Result<_>>()?;
        variants.push(Variant {
            ident: &variant.ident,
            tag,
            fields,
            value,
        });
    }
    let split_in_parts = split_in_parts(&variants)?;
    let enum_ident = &input.ident;
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();
    let existing = || {
        where_clause
            .map(|clause| clause.predicates.iter())
            .into_iter()
            .flatten()
    };
    let tag = tag.unwrap_or_else(|| syn::parse_quote!(::fiole::codec::Bovin<u64>));
    // The tag is followed by the fields of the variant, so it must know
    // where it ends.
    let tag_span = WholeSpan::of(&tag);
    let tag_bound = tag_span.respan(quote!(#tag: ::fiole::codec::SelfDelimiting));
    let tag_encode = tag_span.respan(quote!(#tag: ::fiole::codec::Encode));
    let tag_decode = tag_span.respan(quote!(#tag: ::fiole::codec::Decode));
    // A tag codec that can't write names is reported once, on the tag.
    let name_tag = rename_all
        .as_ref()
        .map(|_| tag_span.respan(quote!(#tag: ::fiole::derive_support::NameTag,)));
    let error = error.as_ref();
    let encode = encode(&variants, &tag, error, enum_ident);
    let decode = decode(&variants, &tag, error, enum_ident);
    let (encode_bounds, decode_bounds) = bounds(&variants, &tag, error);
    // Until rust stabilise the `auto_trait` feature we have to confuse it
    // with higher-ranked types `for<'_>` so it let us implements `SelfDelimiting`
    // only if all the fields of all the variants of the enum implements it.
    let self_delimiting = variants
        .iter()
        .filter_map(|Variant { fields, .. }| fields.last())
        .map(|Field { codec, span, .. }| {
            span.respan(quote!( for<'__fiole> #codec: ::fiole::codec::SelfDelimiting))
        });
    let existing_encode = existing();
    let existing_decode = existing();
    let existing_self_delimiting = existing();
    let parts = if split_in_parts {
        parts::parts(
            input,
            &variants,
            &tag,
            &[&tag_encode, &tag_bound],
            name_tag.as_ref(),
        )?
    } else {
        quote!()
    };

    Ok(quote! {
        #[automatically_derived]
        impl #impl_generics ::fiole::codec::Encode for #enum_ident #ty_generics
        where #(#existing_encode,)* #tag_encode, #tag_bound, #name_tag #(#encode_bounds,)*
        {
            #encode
        }

        #[automatically_derived]
        impl #impl_generics ::fiole::codec::Decode for #enum_ident #ty_generics
        where #(#existing_decode,)* #tag_decode, #tag_bound, #name_tag #(#decode_bounds,)*
        {
            #decode
        }

        #[automatically_derived]
        impl #impl_generics ::fiole::codec::SelfDelimiting for #enum_ident #ty_generics
        where #(#existing_self_delimiting,)* #tag_bound, #(#self_delimiting,)*
        {}

        #parts
    })
}

/// The tag of `variant` in an enum tagged by discriminant.
/// It's its discriminant. A variant without one is refused, and so is `rename`.
fn discriminant<'a>(
    variant: &'a syn::Variant,
    rename: Option<&LitStr>,
    position: usize,
) -> syn::Result<Tag<'a>> {
    if let Some(rename) = rename {
        return Err(syn::Error::new_spanned(
            rename,
            "`rename` gives the name of a variant tagged by name. \
             This enum is tagged by discriminant. \
             Adds `rename_all` to the enum, or remove this `rename` entirely",
        ));
    }
    match &variant.discriminant {
        Some((_, discriminant)) => Ok(Tag::Discriminant(discriminant)),
        None => {
            let ident = &variant.ident;
            Err(syn::Error::new_spanned(
                ident,
                format!(
                    "this variant has no discriminant. \
                     Give it one like so `{ident} = {position}`."
                ),
            ))
        }
    }
}

/// Check whether the enum is split in parts:
/// - either every variants is a part and specifies the codec of its value
/// - or none does and the enum is only meant to be used as a codec
fn split_in_parts(variants: &[Variant]) -> syn::Result<bool> {
    let (first, others) = variants.split_first().expect("the enum has variants");
    for variant in others {
        let (this, other) = match (&first.value, &variant.value) {
            (Some(_), None) => ("has no value", "has one"),
            (None, Some(_)) => ("has a value", "has none"),
            _ => continue,
        };
        return Err(syn::Error::new_spanned(
            variant.ident,
            format!(
                "this variant {this}, but `{}` {other}: give every variant \
                 `#[fiole(value = ...)]` to split the enum in parts, \
                 or none of them to only derive a codec",
                first.ident
            ),
        ));
    }
    Ok(first.value.is_some())
}

/// Generates all the requires bounds of `Encode` and `Decode`.
/// Every fields must implements `Encode` and `Decode`.
/// If the user specified a custom error type, we must also make sure they can
/// convert from their codec error types to their custom type.
/// And every fields except the last must implement `SelfDelimiting`.
/// That applies to all variants.
fn bounds(
    variants: &[Variant],
    tag: &Type,
    error: Option<&Type>,
) -> (Vec<TokenStream>, Vec<TokenStream>) {
    let mut encode = Vec::new();
    let mut decode = Vec::new();
    if let Some(error) = error {
        let tag_span = WholeSpan::of(tag);
        encode.push(tag_span.respan(quote!(
            #error: ::core::convert::From<<#tag as ::fiole::codec::Encode>::Error>
        )));
        decode.push(tag_span.respan(quote!(
            #error: ::core::convert::From<<#tag as ::fiole::codec::Decode>::Error>
        )));
        decode.push(WholeSpan::of(error).respan(quote!(
            #error: ::core::convert::From<::fiole::codec::UnknownTagError>
        )));
    }
    for Variant { fields, .. } in variants {
        let last = fields.len().saturating_sub(1);
        for (
            index,
            Field {
                ty, codec, span, ..
            },
        ) in fields.iter().enumerate()
        {
            encode.push(span.respan(quote!( #codec: ::fiole::codec::Encode)));
            encode.push(span.respan(quote!( #ty: ::fiole::derive_support::EncodedBy<#codec>)));
            decode.push(span.respan(quote!( #codec: ::fiole::codec::Decode)));
            decode.push(span.respan(quote!( #ty: ::fiole::derive_support::DecodedBy<#codec>)));
            if index != last {
                encode.push(span.respan(quote!( #codec: ::fiole::codec::SelfDelimiting)));
                decode.push(span.respan(quote!( #codec: ::fiole::codec::SelfDelimiting)));
            }
            if let Some(error) = error {
                encode.push(span.respan(quote!(
                    #error: ::core::convert::From<<#codec as ::fiole::codec::Encode>::Error>
                )));
                decode.push(span.respan(quote!(
                    #error: ::core::convert::From<<#codec as ::fiole::codec::Decode>::Error>
                )));
            }
        }
    }
    (encode, decode)
}

/// Generates the error type of the codec.
/// It's a huge `EnumErrorN` starting with the error of the tag,
/// followed by the error of each variant. The error of a variant is
/// `Infallible` without fields, the error of its codec with one field, and
/// the `TupleErrorN` of the errors of its codecs when there is several fields.
/// If the user specified their own error type we just return it as-is.
fn error_type(
    variants: &[Variant],
    tag: &Type,
    error: Option<&Type>,
    of: &TokenStream,
) -> TokenStream {
    if let Some(error) = error {
        return quote!(#error);
    }
    let enum_error = format_ident!("EnumError{}", variants.len());
    let payloads = variants
        .iter()
        .map(|Variant { fields, .. }| match &fields[..] {
            [] => quote!(::core::convert::Infallible),
            [Field { codec, .. }] => quote!(<#codec as #of>::Error),
            fields => {
                let tuple_error = format_ident!("TupleError{}", fields.len());
                let errors = fields
                    .iter()
                    .map(|Field { codec, .. }| quote!(<#codec as #of>::Error));
                quote!(::fiole::codec::#tuple_error<#(#errors),*>)
            }
        });
    quote!(::fiole::codec::#enum_error<<#tag as #of>::Error, #(#payloads),*>)
}

/// Generates the code that `.map_err` on the inner codec to wraps their error type
/// into our `EnumErrorN` type and on the right variant.
/// If the user specified their own error type, `?` should converts the errors automatically.
fn wraps(
    fields: &[Field],
    position: usize,
    variants: usize,
    error: Option<&Type>,
) -> Vec<TokenStream> {
    if error.is_some() {
        // we still have to return a `Vec` containing as many elements as the `fields`.
        return fields.iter().map(|_| quote!()).collect();
    }
    let enum_error = format_ident!("EnumError{variants}");
    let variant = format_ident!("V{}", position + 1);
    if let [_] = fields {
        return vec![quote!(.map_err(::fiole::codec::#enum_error::#variant))];
    }
    let tuple_error = format_ident!("TupleError{}", fields.len());
    (1..=fields.len())
        .map(|index| {
            let field = format_ident!("C{index}");
            quote! {
                .map_err(|error| ::fiole::codec::#enum_error::#variant(
                    ::fiole::codec::#tuple_error::#field(error),
                ))
            }
        })
        .collect()
}

/// How the error of the tag becomes the error of the enum.
fn wrap_tag(variants: &[Variant], error: Option<&Type>) -> TokenStream {
    if error.is_some() {
        return quote!();
    }
    let enum_error = format_ident!("EnumError{}", variants.len());
    quote!(.map_err(::fiole::codec::#enum_error::Tag))
}

fn encode(
    variants: &[Variant],
    tag: &Type,
    error: Option<&Type>,
    enum_ident: &Ident,
) -> TokenStream {
    let error_ty = error_type(variants, tag, error, &quote!(::fiole::codec::Encode));
    let wrap_tag = wrap_tag(variants, error);
    let arms =
        variants.iter().enumerate().map(|(position, variant)| {
            let Variant {
                tag: value, fields, ..
            } = variant;
            // All of it has the span of the tag, for errors to point at the tag only
            let item = value.item();
            let value = WholeSpan::of(value).respan(quote!(
                let tag: &<#tag as ::fiole::codec::Encode>::Item = #item;
            ));
            let encodes = fields
            .iter()
            .zip(vars(fields))
            .zip(wraps(fields, position, variants.len(), error))
            .map(|((Field { ty, codec, span, .. }, var), wrap)| {
                // With the span of the field, for an error in it to be the same as
                // the one of its bound, and shown once
                let item = span.respan(quote!(
                    <#ty as ::fiole::derive_support::EncodedBy<#codec>>::borrow_item(#var)
                ));
                quote! {
                    let into = <#codec as ::fiole::codec::Encode>::encode(into, #item) #wrap?;
                }
            });
            let pattern = variant.with_vars(enum_ident);
            quote! {
                #pattern => {
                    #value
                    let into = <#tag as ::fiole::codec::Encode>::encode(into, tag) #wrap_tag?;
                    #(#encodes)*
                    ::core::result::Result::Ok(into)
                }
            }
        });
    quote! {
        type Item = Self;
        type Error = #error_ty;

        fn encode(
            into: ::fiole::codec::EncodingVec<::fiole::codec::Fresh>,
            // We can't spell out `Self::Error` directly as it would be ambiguous
            // with a variant called `Error`. Same for `Item`.
            item: &<Self as ::fiole::codec::Encode>::Item,
        ) -> ::core::result::Result<
            ::fiole::codec::EncodingVec<::fiole::codec::Fresh>,
            <Self as ::fiole::codec::Encode>::Error,
        > {
            match item {
                #(#arms)*
            }
        }
    }
}

fn decode(
    variants: &[Variant],
    tag: &Type,
    error: Option<&Type>,
    enum_ident: &Ident,
) -> TokenStream {
    let error_ty = error_type(variants, tag, error, &quote!(::fiole::codec::Decode));
    let wrap_tag = wrap_tag(variants, error);
    let unknown_tag = quote!(::fiole::derive_support::unknown_tag(bytes, remaining));
    let unknown_tag = match error {
        Some(_) => quote! {
            ::core::convert::From::from(::fiole::codec::UnknownTagError(#unknown_tag))
        },
        None => {
            let enum_error = format_ident!("EnumError{}", variants.len());
            quote!(::fiole::codec::#enum_error::UnknownTag(#unknown_tag))
        }
    };
    let checks = variants.iter().enumerate().map(|(position, variant)| {
        let Variant {
            tag: value, fields, ..
        } = variant;
        let matches = value.matches();
        let decodes = fields
            .iter()
            .zip(vars(fields))
            .zip(wraps(fields, position, variants.len(), error))
            .map(
                |(
                    (
                        Field {
                            ty, codec, span, ..
                        },
                        var,
                    ),
                    wrap,
                )| {
                    let field = span.respan(quote!(
                        <#ty as ::fiole::derive_support::DecodedBy<#codec>>::from_item(
                            <#codec as ::fiole::codec::Decode>::decode(bytes) #wrap?
                        )
                    ));
                    quote!(let #var = #field;)
                },
            );
        let variant = variant.with_vars(enum_ident);
        quote! {
            // If the user specified a discriminant out of the range of a tag it
            // generate a warning when we match on it. But rustc already generates
            // a warning when it was defined so we don't need to output our warning.
            #[allow(unused_comparisons)]
            if #matches {
                #(#decodes)*
                return ::core::result::Result::Ok(#variant);
            }
        }
    });
    quote! {
        type Item = Self;
        type Error = #error_ty;

        // A field written with a codec of `!` (or `Infallible` before Rust
        // 1.100) decodes a value that can't exist: what follows is unreachable,
        // and clippy sees it as a diverging argument of `from_item`.
        #[allow(unreachable_code, clippy::diverging_sub_expression)]
        fn decode(
            bytes: &mut ::fiole::codec::DecodingVec,
        ) -> ::core::result::Result<
            <Self as ::fiole::codec::Decode>::Item,
            <Self as ::fiole::codec::Decode>::Error,
        > {
            let remaining = bytes.remaining();
            let tag = <#tag as ::fiole::codec::Decode>::decode(bytes) #wrap_tag?;
            #(#checks)*
            ::core::result::Result::Err(#unknown_tag)
        }
    }
}
