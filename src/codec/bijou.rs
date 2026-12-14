//! Signed and unsigned integers written with the [bijou](https://github.com/inkandswitch/bijou)
//! formats on as few bytes as possible, with the `bijou` feature.
//!
//! /!\ Contrarily to `bovin`, changing your number from one size to another (e.g. u32 to u64) is
//!     a breaking change to your on disk format.

use std::{convert::Infallible, marker::PhantomData};

use crate::codec::{Decode, DecodingVec, Encode, EncodingVec, Fresh, SelfDelimiting};

/// Codec to encode signed or unsigned integers on a variable size with as few
/// bytes as possible. Based on [`bijoux`](https://docs.rs/bijoux/).
///
/// It supports `u32`, `u64`, `u128`, `i32`, `i64` and `i128`.
///
/// This codec is self-delimiting: it can be followed by other codecs in a tuple of codecs.
///
/// /!\ Contrarily to `bovin`, changing your number from one size to another (e.g. u32 to u64) is
///     a breaking change to your on disk format.
///
/// ```
/// use fiole::codec::{Bijou, Decode, DecodingVec, Encode};
///
/// let bytes = Bijou::<i64>::encode_alloc(&-1).unwrap().finish();
/// assert_eq!(bytes, [0x01]);
/// assert_eq!(Bijou::<i64>::decode(&mut DecodingVec::new(bytes)).unwrap(), -1);
///
/// let bytes = Bijou::<u64>::encode_alloc(&300).unwrap().finish();
/// assert_eq!(bytes.len(), 2);
/// assert_eq!(Bijou::<u64>::decode(&mut DecodingVec::new(bytes)).unwrap(), 300);
/// ```
///
/// # Ordering
///
/// - The unsigned integers sort numerically, like with [`Bovin`](crate::codec::Bovin).
/// - The signed integers are using [zigzag](https://en.wikipedia.org/wiki/Variable-length_quantity#Zigzag_encoding)
///   encoding, they sort by their absolute value: `0, -1, 1, -2, 2, …`.
///   Use [`OrderedI64`](crate::codec::OrderedI64) and friends for keys
///   that must sort numerically.
pub struct Bijou<T>(PhantomData<T>);

impl<T> SelfDelimiting for Bijou<T> {}

impl<T: bijoux::Encode> Encode for Bijou<T> {
    type Item = T;
    type Error = Infallible;

    fn encode(
        into: EncodingVec<Fresh>,
        item: &Self::Item,
    ) -> Result<EncodingVec<Fresh>, Self::Error> {
        let mut ret = into.edit();
        // Encoded on the stack, then copied at once
        ret.extend_from_slice(item.encoded_bytes().as_ref());
        Ok(ret.make_fresh())
    }
}

impl<T: bijoux::Decode> Decode for Bijou<T> {
    type Item = T;
    type Error = T::Error;

    fn decode(bytes: &mut DecodingVec) -> Result<Self::Item, Self::Error> {
        let (n, len) = T::decode(bytes.remaining_slice())?;
        bytes.take_next(len);
        Ok(n)
    }
}

#[cfg(test)]
mod test {
    use super::Bijou;
    use crate::codec::{
        Decode, DecodingVec, Encode, check_order_preserving, check_round_trip,
        check_self_delimiting,
    };

    #[test]
    fn exact_encoding() {
        let encode = |n: i64| Bijou::<i64>::encode_alloc(&n).unwrap().finish();
        assert_eq!(encode(0), [0x00]);
        assert_eq!(encode(-1), [0x01]);
        assert_eq!(encode(1), [0x02]);
        assert_eq!(encode(-124).len(), 1);
        assert_eq!(encode(123).len(), 1);
        assert_eq!(encode(-125).len(), 2);
        assert_eq!(encode(124).len(), 2);
        assert_eq!(encode(i64::MIN).len(), 9);
        assert_eq!(encode(i64::MAX).len(), 9);

        let encode = |n: u64| Bijou::<u64>::encode_alloc(&n).unwrap().finish();
        assert_eq!(encode(0), [0x00]);
        assert_eq!(encode(247).len(), 1);
        assert_eq!(encode(248).len(), 2);
        assert_eq!(encode(u64::MAX).len(), 9);
    }

    #[test]
    fn properties() {
        arbtest::arbtest(check_round_trip::<Bijou<u32>, u32>);
        arbtest::arbtest(check_round_trip::<Bijou<u64>, u64>);
        arbtest::arbtest(check_round_trip::<Bijou<u128>, u128>);
        arbtest::arbtest(check_round_trip::<Bijou<i32>, i32>);
        arbtest::arbtest(check_round_trip::<Bijou<i64>, i64>);
        arbtest::arbtest(check_round_trip::<Bijou<i128>, i128>);

        arbtest::arbtest(check_self_delimiting::<Bijou<u32>, u32>);
        arbtest::arbtest(check_self_delimiting::<Bijou<u64>, u64>);
        arbtest::arbtest(check_self_delimiting::<Bijou<u128>, u128>);
        arbtest::arbtest(check_self_delimiting::<Bijou<i32>, i32>);
        arbtest::arbtest(check_self_delimiting::<Bijou<i64>, i64>);
        arbtest::arbtest(check_self_delimiting::<Bijou<i128>, i128>);

        // Only the unsigned integers keep their order
        arbtest::arbtest(check_order_preserving::<Bijou<u32>, u32>);
        arbtest::arbtest(check_order_preserving::<Bijou<u64>, u64>);
        arbtest::arbtest(check_order_preserving::<Bijou<u128>, u128>);
    }

    #[test]
    fn signed_sort_by_absolute_value() {
        let encode = |n: i64| Bijou::<i64>::encode_alloc(&n).unwrap().finish();
        let mut numbers = [3, -2, 0, 2, -1, 1, -3];
        numbers.sort_by_key(|n| encode(*n));
        assert_eq!(numbers, [0, -1, 1, -2, 2, -3, 3]);
    }

    #[test]
    fn truncated() {
        let bytes = Bijou::<u64>::encode_alloc(&u64::MAX).unwrap().finish();
        Bijou::<u64>::decode(&mut DecodingVec::new(&bytes[..4])).unwrap_err();
        Bijou::<i64>::decode(&mut DecodingVec::new([])).unwrap_err();
    }

    #[test]
    fn decodes_without_copying() {
        crate::test_alloc::assert_decodes_without_allocating::<Bijou<u64>>(&42);
        crate::test_alloc::assert_decodes_without_allocating::<Bijou<i64>>(&i64::MIN);
        crate::test_alloc::assert_decodes_without_allocating::<Bijou<i128>>(&i128::MAX);
    }
}
