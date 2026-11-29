//! What the code of `#[derive(Fiole)]` relies on.
//! It gives the errors about a field a message about that field, the
//! error of an enum the bytes of its unknown tag, checks the value of
//! each part of an enum split in parts, and the tag codec of an enum tagged by name.

use std::borrow::Borrow;

use crate::codec::{Decode, DecodingVec, Encode};
use crate::{Parts, SplitInParts};

/// A field written with the codec `C`: it's the item `C` writes, or borrows it.
#[diagnostic::on_unimplemented(
    message = "a field of type `{Self}` can't be written with the codec `{C}`",
    label = "`{C}` doesn't write a `{Self}`",
    note = "a field must be the item its codec writes, or borrow it"
)]
pub trait EncodedBy<C: Encode + ?Sized> {
    fn borrow_item(&self) -> &C::Item;
}

#[diagnostic::do_not_recommend]
impl<C: Encode + ?Sized, T: Borrow<C::Item> + ?Sized> EncodedBy<C> for T {
    fn borrow_item(&self) -> &C::Item {
        self.borrow()
    }
}

/// A field read with the codec `C`: it's the item `C` reads, or is made from it.
#[diagnostic::on_unimplemented(
    message = "a field of type `{Self}` can't be read with the codec `{C}`",
    label = "`{C}` doesn't read a `{Self}`",
    note = "a field must be the item its codec reads, or be made from it with `From`"
)]
pub trait DecodedBy<C: Decode + ?Sized>: Sized {
    fn from_item(item: C::Item) -> Self;
}

#[diagnostic::do_not_recommend]
impl<C: Decode + ?Sized, T> DecodedBy<C> for T
where
    C::Item: Into<T>,
{
    fn from_item(item: C::Item) -> Self {
        item.into()
    }
}

/// The bytes of the tag of an enum no variant has: what `bytes` read since
/// there were `remaining` bytes left to read, before decoding the tag.
pub fn unknown_tag(bytes: &DecodingVec, remaining: usize) -> Box<[u8]> {
    bytes.read_since(remaining).into()
}

/// Used just to call in [`assert_part_value`] while deriving an enum.
/// It help us check wether the last field of a variant implements [`SplitInParts`].
/// For example:
/// ```ignore
/// #[derive(Fiole)]
/// enum Main {
///   #[fiole(value = Str)]
///   Users(#[fiole(codec = OrderedU32)] u32) = 0,
///   #[fiole(value = Parts)]
///   ValidQueue(#[fiole(codec = Queue)] Queue) = 1,
///   #[fiole(value = Parts)]
///   InvalidQueue {
///     #[fiole(codec = OrderedU32)]
///     id: u32,
///   } = 2,
/// }
/// ```
///
/// The derive macro will generates the following asserts for each variants:
/// ```ignore
/// // `Users`: compiles because `Str` is a codec, it implements `Encode` and `Decode`)
/// const _: () = assert_part_value::<OrderedU32, Str>();
/// // `ValidQueue`: compiles, `Queue` is an enum that can be splitted in sub-parts itself, it implements `SplitInParts`.
/// const _: () = assert_part_value::<Queue, Parts>();
/// // `InvalidQueue`: doesn't compile, its last field `id` is an
/// // `OrderedU32`, which isn't an enum split in parts, but the value is `Parts`.
/// const _: () = assert_part_value::<OrderedU32, Parts>();
/// ```
#[diagnostic::on_unimplemented(
    message = "`{Self}` can't be the value of a part ending with `{Last}`",
    label = "neither a codec, nor `Parts` after an enum split in parts",
    note = "the value of a part is the codec of its values, like `Str`, \
            or `Parts` when the last field of the variant is an enum split in parts"
)]
pub trait PartValue<Last: ?Sized> {}

// Doesn't overlap the impl of `Parts`, which fiole knows isn't a codec
#[diagnostic::do_not_recommend]
impl<Last: ?Sized, Value: Decode + ?Sized> PartValue<Last> for Value {}

impl<Last: SplitInParts + ?Sized> PartValue<Last> for Parts {}

/// Fails to compile when `Value` can't be the value of a part ending with a
/// field written with `Last`, `Unit` for a variant without fields: called
/// in a `const _` by the derive, for the error to point at the enum rather
/// than at where the part is opened.
pub const fn assert_part_value<Last: ?Sized, Value: PartValue<Last> + ?Sized>() {}

/// Anything implementing this trait can be used to encode and decode the tags of an
/// enum when using `rename_all`.
pub trait NameTag: Encode<Item = str> + Decode<Item: Borrow<str>> {}

impl<C: Encode<Item = str> + Decode<Item: Borrow<str>> + ?Sized> NameTag for C {}

#[cfg(test)]
mod test {
    use super::assert_part_value;
    use crate::codec::{DecodeIgnore, LazyDecode, OrderedU32, Str, Unit, U8};
    use crate::{Parts, SplitInParts};

    enum Queue {}

    impl SplitInParts for Queue {
        type Tag = U8;
    }

    #[test]
    fn a_part_is_valued_by_a_codec_or_by_parts_after_an_enum_split_in_parts() {
        const {
            assert_part_value::<OrderedU32, Str>();
            assert_part_value::<Unit, Str>();
            assert_part_value::<Queue, Str>();
            assert_part_value::<Unit, LazyDecode<Str>>();
            assert_part_value::<Unit, DecodeIgnore>();
            assert_part_value::<Queue, Parts>();
        }
    }
}
