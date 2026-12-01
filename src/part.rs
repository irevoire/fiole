use std::marker::PhantomData;

use crate::codec::{Encode, SelfDelimiting};

/// A part of a keyspace split by the enum `Parent`.
/// This represents the key of one of its variant.
/// It holds both the way to read and write the tag of its variant, and the type of its value.
pub struct Part<Parent: SplitInParts, Key, Value>
where
    <Parent::Tag as Encode>::Item: 'static,
{
    pub(crate) tag: &'static <Parent::Tag as Encode>::Item,
    marker: PhantomData<(Parent, Key, Value)>,
}

impl<Parent: SplitInParts, Key, Value> Part<Parent, Key, Value>
where
    <Parent::Tag as Encode>::Item: 'static,
{
    /// The part tagged `tag`. Only called by `#[derive(Fiole)]`, which gives
    /// each variant its own.
    #[doc(hidden)]
    pub const fn new(tag: &'static <Parent::Tag as Encode>::Item) -> Self {
        Part {
            tag,
            marker: PhantomData,
        }
    }
}

// Can't derive it as rust forces the generics to implements Clone as well
impl<Parent: SplitInParts, Key, Value> Clone for Part<Parent, Key, Value>
where
    <Parent::Tag as Encode>::Item: 'static,
{
    fn clone(&self) -> Self {
        *self
    }
}

impl<Parent: SplitInParts, Key, Value> Copy for Part<Parent, Key, Value> where
    <Parent::Tag as Encode>::Item: 'static
{
}

/// The value of a keyspace split in parts. It's the equivalent of [`Unspecified`](crate::codec::Unspecified).
/// It's not a codec and can't be used to read or write anything to the db.
/// The key must be specified further before you can read or write anything.
pub enum Parts {}

/// An enum whose variants are the parts of a keyspace, opened with
/// [`Keyspace::part`](crate::Keyspace::part).
#[diagnostic::on_unimplemented(
    message = "`{Self}` isn't an enum split in parts",
    label = "only an enum deriving `Fiole` whose variants give `value` is split into parts",
    note = "give the part the codec of its values instead of `Parts`, like `#[fiole(value = Str)]`"
)]
pub trait SplitInParts {
    /// The codec used to write the variant's tag.
    type Tag: Encode + SelfDelimiting;
}
