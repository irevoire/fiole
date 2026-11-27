//! The impls of `#[derive(Fiole)]` on an enum.

use proc_macro2::TokenStream;
use quote::{format_ident, quote, quote_spanned};
use syn::spanned::Spanned;
use syn::{DataEnum, DeriveInput, Expr, Ident, Type};

use super::MAX_FIELDS;
use crate::attrs::{self, EnumContainer};

/// The most variants an enum can have without its own error.
/// Afterward the user must specify their own custom error type.
const MAX_VARIANTS: usize = 32;

/// A variant of the enum, and the tag it's written with.
struct Variant<'a> {
    ident: &'a Ident,
    /// Its discriminant, which is the value of its tag.
    tag: &'a Expr,
}

pub fn codec(input: &DeriveInput, data: &DataEnum) -> syn::Result<TokenStream> {
    let EnumContainer { tag, error } = attrs::enum_container(&input.attrs)?;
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
                "can't handle enums of more than {MAX_VARIANTS} variants.\
                Consider splitting the enum or providing your own error type:\
                `#[fiole(error = MyError)]`"
            ),
        ));
    }
    let mut variants = Vec::new();
    for (position, variant) in data.variants.iter().enumerate() {
        attrs::variant(variant)?;
        let Some((_, discriminant)) = &variant.discriminant else {
            let ident = &variant.ident;
            return Err(syn::Error::new_spanned(
                ident,
                format!(
                    "TODO(commit 12, suggest `rename_all`): this variant has no discriminant, \
                     give it one like so: `{ident} = {position}`"
                ),
            ));
        };
        if let Some(field) = variant.fields.iter().nth(MAX_FIELDS) {
            return Err(syn::Error::new_spanned(
                field,
                format!(
                    "a variant of an enum deriving `Fiole` can have at most {MAX_FIELDS} fields.\
                    Consider splitting your fields in two or more structs."
                ),
            ));
        }
        for field in &variant.fields {
            attrs::field(field)?;
        }
        if !variant.fields.is_empty() {
            return Err(syn::Error::new_spanned(
                &variant.fields,
                "TODO(commit 5): only the variants without fields are supported for now",
            ));
        }
        variants.push(Variant {
            ident: &variant.ident,
            tag: discriminant,
        });
    }
    if let Some(error) = error {
        return Err(syn::Error::new_spanned(
            error,
            "TODO(commit 6): `error` is not supported on an enum for now",
        ));
    }

    let enum_ident = &input.ident;
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();
    let existing = || {
        where_clause
            .map(|clause| clause.predicates.iter())
            .into_iter()
            .flatten()
    };
    let tag = tag.unwrap_or_else(|| syn::parse_quote!(::fiole::codec::VarU64));
    // The tag is followed by the fields of the variant, so it must know
    // where it ends.
    let tag_bound = quote_spanned!(tag.span()=> #tag: ::fiole::codec::SelfDelimiting);
    let tag_encode = quote_spanned!(tag.span()=> #tag: ::fiole::codec::Encode);
    let tag_decode = quote_spanned!(tag.span()=> #tag: ::fiole::codec::Decode);
    let encode = encode(&variants, &tag, enum_ident);
    let decode = decode(&variants, &tag, enum_ident);
    let existing_encode = existing();
    let existing_decode = existing();
    let existing_self_delimiting = existing();

    Ok(quote! {
        #[automatically_derived]
        impl #impl_generics ::fiole::codec::Encode for #enum_ident #ty_generics
        where #(#existing_encode,)* #tag_encode, #tag_bound,
        {
            #encode
        }

        #[automatically_derived]
        impl #impl_generics ::fiole::codec::Decode for #enum_ident #ty_generics
        where #(#existing_decode,)* #tag_decode, #tag_bound,
        {
            #decode
        }

        #[automatically_derived]
        impl #impl_generics ::fiole::codec::SelfDelimiting for #enum_ident #ty_generics
        where #(#existing_self_delimiting,)* #tag_bound,
        {}
    })
}

/// The error type of the codec on a specific field.
/// Generate the proper `EnumErrorN` containing the encoding/decoding error of
/// the tag.
/// TODO: Currently, all the fields are tagged as `Infallible` because we don't
/// handle proper enum types but only unit variants.
fn error_type(variants: &[Variant], tag: &Type, of: &TokenStream) -> TokenStream {
    let enum_error = format_ident!("EnumError{}", variants.len());
    let payloads = variants.iter().map(|_| quote!(::core::convert::Infallible));
    quote!(::fiole::codec::#enum_error<<#tag as #of>::Error, #(#payloads),*>)
}

fn encode(variants: &[Variant], tag: &Type, enum_ident: &Ident) -> TokenStream {
    let error = error_type(variants, tag, &quote!(::fiole::codec::Encode));
    let enum_error = format_ident!("EnumError{}", variants.len());
    let arms = variants.iter().map(|Variant { ident, tag: value }| {
        // The error should point to the user defined discriminant and not to our generated code
        let value = quote_spanned!(value.span()=>
            let tag: &<#tag as ::fiole::codec::Encode>::Item = &(#value);
        );
        quote! {
            #enum_ident::#ident => {
                #value
                <#tag as ::fiole::codec::Encode>::encode(into, tag)
                    .map_err(::fiole::codec::#enum_error::Tag)
            }
        }
    });
    quote! {
        type Item = Self;
        type Error = #error;

        fn encode(
            into: ::fiole::codec::EncodingVec<::fiole::codec::Fresh>,
            item: &Self::Item,
        ) -> ::core::result::Result<::fiole::codec::EncodingVec<::fiole::codec::Fresh>, Self::Error> {
            match item {
                #(#arms)*
            }
        }
    }
}

fn decode(variants: &[Variant], tag: &Type, enum_ident: &Ident) -> TokenStream {
    let error = error_type(variants, tag, &quote!(::fiole::codec::Decode));
    let enum_error = format_ident!("EnumError{}", variants.len());
    let checks = variants.iter().map(|Variant { ident, tag: value }| {
        let matches = quote_spanned!(value.span()=> tag == (#value));
        quote! {
            // If the user specified a discriminant out of the range of a tag it
            // generate a warning when we match on it. But rustc already generates
            // a warning when it was defined so we don't need to output our warning.
            #[allow(unused_comparisons)]
            if #matches {
                return ::core::result::Result::Ok(#enum_ident::#ident);
            }
        }
    });
    quote! {
        type Item = Self;
        type Error = #error;

        fn decode(
            bytes: &mut ::fiole::codec::DecodingVec,
        ) -> ::core::result::Result<Self::Item, Self::Error> {
            let remaining = bytes.remaining();
            let tag = <#tag as ::fiole::codec::Decode>::decode(bytes)
                .map_err(::fiole::codec::#enum_error::Tag)?;
            #(#checks)*
            ::core::result::Result::Err(::fiole::codec::#enum_error::UnknownTag(
                ::fiole::derive_support::unknown_tag(bytes, remaining),
            ))
        }
    }
}
