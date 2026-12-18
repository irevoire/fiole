use std::error::Error as StdError;
use std::fmt;
use std::marker::PhantomData;

use crate::codec::{Decode, DecodingVec, Encode, EncodingVec, Fresh, SelfDelimiting};

/// Describe a list of items all written with the codec `C`, one after the other.
///
/// It encodes a slice of items and decodes them back in a [`Vec`], reading items
/// with `C` until no bytes are left. An empty list writes nothing.
/// `C` must be [`SelfDelimiting`] since `Repeated` don't know the size of its items.
///
/// The items are written in the order of the slice, nothing is reordered and nothing
/// is inserted between the items.
/// Which means that if `C` maintains the order of its items when encoded, the
/// bytes of two lists compare like the lists themselves in rust:
/// - `[1]` < `[1, 0]` < `[1, 2]` < `[2]`.
///
/// /!\ This codec is final: it reads everything till the end, so it can only be
///     the last element of a tuple of codecs. To put it anywhere else, wrap it
///     in a [`SizedCodec`](crate::codec::SizedCodec).
///
/// /!\ An item written on zero bytes, like the one of a [`Constant`](crate::codec::Constant)
///     with an empty pattern, can't be counted back: the list is read back empty.
///
/// ```
/// use fiole::byteorder::BigEndian;
/// use fiole::codec::{Decode, DecodingVec, Encode, Repeated, U16};
///
/// let bytes = Repeated::<U16<BigEndian>>::encode_alloc(&[1, 2, 3]).unwrap().finish();
/// assert_eq!(bytes, b"\x00\x01\x00\x02\x00\x03");
/// let list = Repeated::<U16<BigEndian>>::decode(&mut DecodingVec::new(bytes)).unwrap();
/// assert_eq!(list, [1, 2, 3]);
/// ```
///
/// The items must know where they end:
///
/// ```compile_fail,E0599
/// use fiole::codec::{Decode, DecodingVec, Repeated, Str};
///
/// Repeated::<Str>::decode(&mut DecodingVec::new(b"ab"));
/// ```
pub struct Repeated<C>(PhantomData<C>);

impl<C: Encode + SelfDelimiting> Encode for Repeated<C>
where
    C::Item: Sized,
{
    type Item = [C::Item];
    type Error = C::Error;

    fn encode(
        mut into: EncodingVec<Fresh>,
        items: &Self::Item,
    ) -> Result<EncodingVec<Fresh>, Self::Error> {
        for item in items {
            into = C::encode(into, item)?;
        }
        Ok(into)
    }
}

impl<C: Decode + SelfDelimiting> Decode for Repeated<C> {
    type Item = Vec<C::Item>;
    type Error = RepeatedError<C::Error>;

    fn decode(bytes: &mut DecodingVec) -> Result<Self::Item, Self::Error> {
        let mut items = Vec::new();
        while !bytes.is_empty() {
            let index = items.len();
            let remaining = bytes.remaining();
            let item = C::decode(bytes).map_err(|error| RepeatedError::Item { index, error })?;
            // An item read on zero bytes would be read again forever.
            if bytes.remaining() == remaining {
                return Err(RepeatedError::NothingRead { index });
            }
            items.push(item);
        }
        Ok(items)
    }
}

/// The bytes can't be read as a list with [`Repeated`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RepeatedError<E> {
    /// The item at `index` can't be decoded.
    Item { index: usize, error: E },
    /// The item at `index` was decoded without reading any byte, but bytes
    /// are left after it which means we're going in an infinite loop.
    NothingRead { index: usize },
}

impl<E: fmt::Display> fmt::Display for RepeatedError<E> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            RepeatedError::Item { index, error } => {
                write!(f, "the item at index {index} can't be decoded: {error}")
            }
            RepeatedError::NothingRead { index } => write!(
                f,
                "the item at index {index} was decoded without reading any byte, but bytes are left"
            ),
        }
    }
}

impl<E: StdError + 'static> StdError for RepeatedError<E> {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match self {
            RepeatedError::Item { error, .. } => Some(error),
            RepeatedError::NothingRead { .. } => None,
        }
    }
}

#[cfg(test)]
mod test {
    use crate::byteorder::BigEndian;
    use crate::codec::{
        Constant, Decode, DecodingVec, Encode, OrderedU32, Pattern, Repeated, RepeatedError,
        SizedCodec, Str, Terminated, U8, U16, check_round_trip,
    };

    #[test]
    fn round_trip() {
        arbtest::arbtest(check_round_trip::<Repeated<U8>, Vec<u8>>);
        arbtest::arbtest(check_round_trip::<Repeated<OrderedU32>, Vec<u32>>);
        arbtest::arbtest(check_round_trip::<Repeated<(U8, U16<BigEndian>)>, Vec<(u8, u16)>>);
    }

    #[test]
    fn empty_list_is_nothing() {
        let bytes = Repeated::<U16<BigEndian>>::encode_alloc(&[])
            .unwrap()
            .finish();
        assert_eq!(bytes, b"");
        let list = Repeated::<U16<BigEndian>>::decode(&mut DecodingVec::new(bytes)).unwrap();
        assert!(list.is_empty());
    }

    #[test]
    fn items_of_different_sizes() {
        // `&Terminated<Str>` writes a `&str`, a `Sized` item.
        type Names<'a> = Repeated<&'a Terminated<Str>>;
        let bytes = Names::encode_alloc(&["kefir", "", "echo"])
            .unwrap()
            .finish();
        assert_eq!(bytes, b"kefir\0\0echo\0");
        let names = Names::decode(&mut DecodingVec::new(bytes)).unwrap();
        let names: Vec<&str> = names.iter().map(|name| &**name).collect();
        assert_eq!(names, ["kefir", "", "echo"]);
    }

    #[test]
    fn truncated_item() {
        let mut bytes = DecodingVec::new(b"\x00\x01\x00\x02\x00");
        let error = Repeated::<U16<BigEndian>>::decode(&mut bytes).unwrap_err();
        assert!(matches!(error, RepeatedError::Item { index: 2, .. }));
        insta::assert_snapshot!(error, @"the item at index 2 can't be decoded: failed to fill whole buffer");
    }

    enum Nothing {}

    impl Pattern for Nothing {
        const PATTERN: &'static [u8] = b"";
    }

    #[test]
    fn item_without_bytes() {
        type Nothings = Repeated<Constant<Nothing>>;
        // Written on zero bytes: read back empty.
        let bytes = Nothings::encode_alloc(&[(), ()]).unwrap().finish();
        assert_eq!(bytes, b"");
        assert!(
            Nothings::decode(&mut DecodingVec::new(bytes))
                .unwrap()
                .is_empty()
        );
        // And it doesn't read the same item forever when bytes are left.
        let error = Nothings::decode(&mut DecodingVec::new(b"junk")).unwrap_err();
        insta::assert_snapshot!(error, @"the item at index 0 was decoded without reading any byte, but bytes are left");
    }

    #[test]
    fn last_in_a_tuple() {
        type Codec<'a> = (U8, &'a Repeated<U8>);
        let bytes = Codec::encode_alloc(&(7, &[1, 2][..])).unwrap().finish();
        assert_eq!(bytes, b"\x07\x01\x02");
        let decoded = Codec::decode(&mut DecodingVec::new(bytes)).unwrap();
        assert_eq!(decoded, (7, vec![1, 2]));
    }

    #[test]
    fn anywhere_when_sized() {
        type Codec<'a> = (&'a SizedCodec<Repeated<U8>>, U8);
        let bytes = Codec::encode_alloc(&(&[1, 2][..], 7)).unwrap().finish();
        assert_eq!(bytes, b"\x00\x00\x00\x02\x01\x02\x07");
        let decoded = Codec::decode(&mut DecodingVec::new(bytes)).unwrap();
        assert_eq!(decoded, (vec![1, 2], 7));
    }

    #[test]
    fn keeps_the_order_of_its_items() {
        let encode = |list: &[u32]| Repeated::<OrderedU32>::encode_alloc(list).unwrap().finish();
        let lists: [&[u32]; 5] = [&[], &[1], &[1, 0], &[1, 2], &[2]];
        for pair in lists.windows(2) {
            assert!(encode(pair[0]) < encode(pair[1]), "{pair:?}");
        }
    }
}
