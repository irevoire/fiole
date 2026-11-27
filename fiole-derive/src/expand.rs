//! The impls of `#[derive(Fiole)]`.

mod enums;
mod structs;

use proc_macro2::{Group, Span, TokenStream, TokenTree};
use quote::ToTokens;
use syn::{Data, DeriveInput, Member, Type};

use crate::attrs;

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

/// A field of a struct or of a variant, and the codec it's written with.
struct Field {
    member: Member,
    ty: Type,
    codec: Type,
    /// When there is an error we want to point to the whole path of the codec.
    /// This span merges the first to last spans of the type path, i.e: `fiole(codec = "that part")]`.
    span: WholeSpan,
}

impl Field {
    /// The field at `index`, whose `#[fiole(codec = ...)]` must give the codec.
    fn new(index: usize, field: &syn::Field) -> syn::Result<Field> {
        let codec = attrs::field(field)?;
        Ok(Field {
            member: field
                .ident
                .clone()
                .map_or_else(|| Member::from(index), Member::Named),
            ty: field.ty.clone(),
            span: WholeSpan::of(&codec),
            codec,
        })
    }
}

/// Where the errors about some tokens point: all of them, like all of
/// `fiole::codec::OrderedU32`, and not only its first token.
///
/// This whole type should not exists. It's only there because `Span::join` is
/// nightly only.
#[derive(Clone, Copy)]
struct WholeSpan {
    start: Span,
    end: Span,
}

impl WholeSpan {
    fn of(tokens: &impl ToTokens) -> WholeSpan {
        let mut tokens = tokens.to_token_stream().into_iter();
        let start = tokens
            .next()
            .map_or_else(Span::call_site, |token| token.span());
        let end = tokens.last().map_or(start, |token| token.span());
        WholeSpan { start, end }
    }

    /// The whole point of this type is to use this method.
    /// It let us "join" the `start` and `end` `Span` contained in `self` and
    /// "applies" them to the provided token stream.
    fn respan(self, tokens: TokenStream) -> TokenStream {
        let mut first = true;
        self.respan_inner(tokens, &mut first)
    }

    fn respan_inner(self, tokens: TokenStream, first: &mut bool) -> TokenStream {
        tokens
            .into_iter()
            .map(|mut token| {
                let span = if std::mem::take(first) {
                    self.start
                } else {
                    self.end
                };
                if let TokenTree::Group(group) = &token {
                    let stream = self.respan_inner(group.stream(), first);
                    let mut respanned = Group::new(group.delimiter(), stream);
                    respanned.set_span(span);
                    return TokenTree::Group(respanned);
                }
                token.set_span(span);
                token
            })
            .collect()
    }
}
