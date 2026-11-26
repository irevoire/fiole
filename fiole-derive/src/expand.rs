//! The impls of `#[derive(Fiole)]`.

mod enums;
mod structs;

use proc_macro2::TokenStream;
use syn::{Data, DeriveInput};

/// The most fields a struct or a variant can have.
/// Afterward the user should specify a custom error type
const MAX_FIELDS: usize = 19;

pub fn codec(input: &DeriveInput) -> syn::Result<TokenStream> {
    match &input.data {
        Data::Struct(data) => structs::codec(input, data),
        Data::Enum(data) => enums::codec(input, data),
        Data::Union(data) => Err(syn::Error::new(
            data.union_token.span,
            "`Fiole` can't be derived for a union: only for a struct or an enum",
        )),
    }
}
