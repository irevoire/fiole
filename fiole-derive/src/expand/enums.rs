//! The impls of `#[derive(Fiole)]` on an enum.

use proc_macro2::TokenStream;
use syn::{DataEnum, DeriveInput};

use super::MAX_FIELDS;
use crate::attrs::{self, EnumContainer};

/// The most variants an enum can have without its own error.
/// Afterward the user must specify their own custom error type.
const MAX_VARIANTS: usize = 32;

pub fn codec(input: &DeriveInput, data: &DataEnum) -> syn::Result<TokenStream> {
    let EnumContainer { tag: _, error } = attrs::enum_container(&input.attrs)?;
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
    for (position, variant) in data.variants.iter().enumerate() {
        attrs::variant(variant)?;
        if variant.discriminant.is_none() {
            let ident = &variant.ident;
            return Err(syn::Error::new_spanned(
                ident,
                format!(
                    "TODO(commit 12, suggest `rename_all`): this variant has no discriminant, \
                     give it one like so: `{ident} = {position}`"
                ),
            ));
        }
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
    }
    Err(syn::Error::new(
        data.enum_token.span,
        "TODO(commit 4): `Fiole` can't be derived for an enum yet",
    ))
}
