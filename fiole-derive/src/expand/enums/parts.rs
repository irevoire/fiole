//! What `#[derive(Fiole)]` adds to an enum split into multiples parts.

use std::collections::HashMap;

use convert_case::{Case, Casing};
use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{DeriveInput, Type};

use super::Variant;
use crate::expand::{Field, WholeSpan};

/// Generates the `SplitInParts` impl, one const per variant and `keyspace`.
/// `tag_bounds` are the bounds the tag codec must meet.
pub fn parts(
    input: &DeriveInput,
    variants: &[Variant],
    tag: &Type,
    tag_bounds: &[&TokenStream],
    name_tag: Option<&TokenStream>,
) -> syn::Result<TokenStream> {
    let enum_ident = &input.ident;
    let vis = &input.vis;
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();
    let existing = || {
        where_clause
            .map(|clause| clause.predicates.iter())
            .into_iter()
            .flatten()
    };
    let existing_split = existing();
    let existing_consts = existing();
    // Without generics, a bad tag is reported once, on `type Tag`.
    // A bound would make the consts report it a second time.
    // With generics, the tag can depend on them, so it needs the bound.
    let tag_bounds = if input.generics.params.is_empty() {
        &[]
    } else {
        tag_bounds
    };

    // Two variants can give the same const name, like `FooBar` and `Foo_Bar`
    let mut names = HashMap::new();
    let mut consts = Vec::new();
    for variant in variants {
        let name = variant.ident.to_string().to_case(Case::Constant);
        // `Enum::A` would always be the variant, never the const
        if *variant.ident == name {
            return Err(syn::Error::new_spanned(
                variant.ident,
                format!(
                    "the const of this part would be named `{name}` like the variant. \
                     Rust would always pick the variant. Rename it, like `{}`",
                    name.to_case(Case::Pascal)
                ),
            ));
        }
        if let Some(first) = names.insert(name.clone(), variant.ident) {
            return Err(syn::Error::new_spanned(
                variant.ident,
                format!(
                    "`{first}` and `{}` both give the const `{name}`. Rename one of them",
                    variant.ident
                ),
            ));
        }
        consts.push(part(variant, &name, enum_ident, vis));
    }

    Ok(quote! {
        #[automatically_derived]
        impl #impl_generics ::fiole::SplitInParts for #enum_ident #ty_generics
        where #(#existing_split,)* #(#tag_bounds,)*
        {
            type Tag = #tag;
        }

        impl #impl_generics #enum_ident #ty_generics
        where #(#existing_consts,)* #name_tag
        {
            #(#consts)*

            /// Opens the fjall keyspace `name`, split in the parts of this enum.
            #vis fn keyspace(
                db: &::fiole::Database,
                name: &str,
                options: impl ::core::ops::FnOnce() -> ::fiole::KeyspaceCreateOptions,
            ) -> ::core::result::Result<
                ::fiole::Keyspace<Self, ::fiole::Parts, ::fiole::Root>,
                ::fiole::fjall::Error,
            > {
                db.keyspace(name, options)
            }
        }
    })
}

/// The const of the part of `variant`, named `name`.
fn part(
    variant: &Variant,
    name: &str,
    enum_ident: &syn::Ident,
    vis: &syn::Visibility,
) -> TokenStream {
    let const_ident = format_ident!("{name}", span = variant.ident.span());
    let key = key(&variant.fields);
    let value = variant
        .value
        .as_ref()
        .expect("every variant of a split enum has a value");
    let doc = format!("The part of [`{enum_ident}::{}`].", variant.ident);
    // It has the span of the tag.
    // A tag the codec can't write is reported on it.
    let tag = variant.tag.item();
    // Checks the value of the part.
    // It's only `Parts` when the last field is an enum split in parts.
    // The span of the value makes the error point at it.
    let last = match variant.fields.last() {
        Some(Field { codec, .. }) => quote!(#codec),
        None => quote!(::fiole::codec::Unit),
    };
    // Only our own tokens are respanned: `#last` and `#value` keep their spans,
    // or rust-analyzer will lose their provenance
    let assert = WholeSpan::of(value).respan(quote!(::fiole::derive_support::assert_part_value));
    let check = quote!(#assert::<#last, #value>());
    quote! {
        #[doc = #doc]
        #vis const #const_ident: ::fiole::Part<Self, #key, #value> = {
            // We're making our check _inside_ of the const definition so we don't have
            // to name and declare a const block just for that.
            #check;
            ::fiole::Part::new(#tag)
        };
    }
}

/// The key of a part.
/// It's `Unit` without fields, the codec of the field with one,
/// and the tuple of the codecs with several.
fn key(fields: &[Field]) -> TokenStream {
    match fields {
        [] => quote!(::fiole::codec::Unit),
        [Field { codec, .. }] => quote!(#codec),
        fields => {
            let codecs = fields.iter().map(|Field { codec, .. }| codec);
            quote!((#(#codecs),*))
        }
    }
}
