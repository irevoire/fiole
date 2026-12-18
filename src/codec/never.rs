use std::convert::Infallible;
use std::error::Error as StdError;
use std::fmt;

use crate::codec::{Decode, DecodingVec, Encode, EncodingVec, Fresh, SelfDelimiting};

// The codec of the values that can't exist.
// It can't encode anything since there is nothing to
// encode, and every bytes fail to decode with a `NeverError`.
//
// It's useful to forbid a field, a value or a tag at compile time:
// - the field of a variant that can't be made, like a part only its
//   you're not allowed to write.
// - the values of a keyspace that must stay empty.
// - the tag of an enum split in parts whose parts can't be opened from
//   outside, as no `Part` can be made without a tag.

/// Never encodes anything.
impl Encode for Infallible {
    type Item = Infallible;
    type Error = Infallible;

    fn encode(
        _into: EncodingVec<Fresh>,
        item: &Self::Item,
    ) -> Result<EncodingVec<Fresh>, Self::Error> {
        match *item {}
    }
}

/// Never decodes anything: every bytes are an error.
impl Decode for Infallible {
    type Item = Infallible;
    type Error = NeverError;

    fn decode(_bytes: &mut DecodingVec) -> Result<Self::Item, Self::Error> {
        Err(NeverError)
    }
}

/// There is nothing to delimit.
impl SelfDelimiting for Infallible {}

/// Some bytes were decoded with [`Infallible`], or `!`, which has no value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NeverError;

impl fmt::Display for NeverError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("nothing can be decoded as `!`, it has no value")
    }
}

impl StdError for NeverError {}

#[cfg(test)]
mod test {
    use std::convert::Infallible;

    use crate::codec::{Decode, DecodingVec, Encode, NeverError, SelfDelimiting, Str, U8};
    use crate::{Database, KeyspaceCreateOptions, Part, SplitInParts};

    #[test]
    fn every_bytes_fail_to_decode() {
        for bytes in [&[][..], &[0], b"kefir"] {
            let mut bytes = DecodingVec::new(bytes);
            assert_eq!(Infallible::decode(&mut bytes).unwrap_err(), NeverError);
        }
        insta::assert_snapshot!(NeverError, @"nothing can be decoded as `!`, it has no value");
    }

    #[test]
    fn can_be_anywhere_in_a_tuple() {
        fn assert_self_delimiting<C: SelfDelimiting>() {}
        assert_self_delimiting::<Infallible>();
        let mut bytes = DecodingVec::new(vec![1, 2]);
        assert!(<(U8, Infallible, U8)>::decode(&mut bytes).is_err());
        // It encodes nothing, there is no tuple to encode
        fn assert_encode<C: Encode>() {}
        assert_encode::<(U8, Infallible, U8)>();
    }

    #[test]
    fn a_keyspace_whose_values_cant_be_written() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::builder(dir.path()).unwrap();
        let forbidden = db
            .keyspace::<Str, Infallible>("forbidden", KeyspaceCreateOptions::default)
            .unwrap();
        let mut wtxn = db.write_tx().unwrap();
        assert!(forbidden.get(&wtxn, "kefir").unwrap().is_none());
        // Someone wrote there anyway
        let bytes = forbidden.remap_value_type::<Str>();
        bytes.insert(&mut wtxn, "kefir", "woof").unwrap();
        let error = forbidden.get(&wtxn, "kefir").unwrap_err();
        insta::assert_snapshot!(error, @"value codec error: nothing can be decoded as `!`, it has no value");
    }

    /// An enum split in parts no one can open: its tag can't be written.
    enum Sealed {}

    impl SplitInParts for Sealed {
        type Tag = Infallible;
    }

    #[test]
    fn a_tag_without_parts() {
        // A `Part<Sealed, _, _>` needs a `&'static Infallible`, there is none
        fn assert_split<P: SplitInParts>() {}
        assert_split::<Sealed>();
        let _: Option<Part<Sealed, U8, Str>> = None;
    }
}
