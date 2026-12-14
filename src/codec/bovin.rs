//! Unsigned integers written with [`bovin`] on as few bytes as possible, in an
//! order-preserving format which is ideal for keys.
//!
//! It's a default feature because it's used to encode the discriminant of the
//! enums by default.
//! 🐮

use std::{convert::Infallible, marker::PhantomData};

use crate::codec::{Decode, DecodingVec, Encode, EncodingVec, Fresh, SelfDelimiting};

/// Why a [`Bovin`] number couldn't be decoded.
pub use bovin::DecodeError as BovinDecodeError;

/// Codec to encode unsigned integers on a variable size with as few  bytes as possible.
/// Based on [`bovin`](https://docs.rs/bovin/).
///
/// This codec is self-delimiting: it can be followed by other codecs in a tuple of codecs.
///
/// ```
/// use fiole::codec::{Bovin, Decode, DecodingVec, Encode};
///
/// assert_eq!(Bovin::<u64>::encode_alloc(&42).unwrap().finish(), [42]);
/// assert_eq!(Bovin::<u32>::encode_alloc(&300).unwrap().finish(), [0xE0, 0x4C]);
///
/// let big = Bovin::<u64>::encode_alloc(&300).unwrap().finish();
/// let small = Bovin::<u64>::encode_alloc(&42).unwrap().finish();
/// assert!(small < big);
/// assert_eq!(Bovin::<u16>::decode(&mut DecodingVec::new(big)).unwrap(), 300);
/// ```
///
/// Note: The generic type specified doesn't impact the format at all but it may
/// stops you from deserializing large numbers if your chosen type is too small.
/// However, changing your code from a `u32` to `u64` doesn't break the on-disk
/// format.
pub struct Bovin<T>(PhantomData<T>);

impl<T> SelfDelimiting for Bovin<T> {}

impl<T: bovin::Unsigned> Encode for Bovin<T> {
    type Item = T;
    type Error = Infallible;

    fn encode(
        into: EncodingVec<Fresh>,
        item: &Self::Item,
    ) -> Result<EncodingVec<Fresh>, Self::Error> {
        let mut ret = into.edit();
        // Allocating `MAX_LEN` means bovin will be able to use a u128 as a buffer for the
        // number making the serialization faster (and avoiding slow memcpy calls).
        ret.resize(bovin::MAX_LEN, 0);
        let len = bovin::encode_into(*item, &mut ret).expect("MAX_LEN fits every number");
        ret.truncate(len);
        Ok(ret.make_fresh())
    }
}

impl<T: bovin::Unsigned> Decode for Bovin<T> {
    type Item = T;
    type Error = BovinDecodeError;

    fn decode(bytes: &mut DecodingVec) -> Result<Self::Item, Self::Error> {
        let (n, len) = bovin::decode(bytes.remaining_slice())?;
        bytes.take_next(len);
        Ok(n)
    }
}

#[cfg(test)]
mod test {
    use super::{Bovin, BovinDecodeError};
    use crate::codec::{
        Decode, DecodingVec, Encode, check_order_preserving, check_round_trip,
        check_self_delimiting,
    };

    #[test]
    fn exact_encoding() {
        let encode = |n: u64| Bovin::<u64>::encode_alloc(&n).unwrap().finish();
        assert_eq!(encode(0), [0x00]);
        assert_eq!(encode(223), [0xDF]);
        assert_eq!(encode(224), [0xE0, 0x00]);
        assert_eq!(encode(300), [0xE0, 0x4C]);
        assert_eq!(encode(2_271), [0xE7, 0xFF]);
        assert_eq!(encode(2_272), [0xE8, 0x00, 0x00]);
        assert_eq!(encode(u64::MAX).len(), 9);
    }

    #[test]
    fn same_encoding_whatever_the_type() {
        for n in [0_u16, 223, 224, 300, 2_271, 2_272, u16::MAX] {
            let small = Bovin::<u16>::encode_alloc(&n).unwrap().finish();
            let big = Bovin::<u128>::encode_alloc(&(n as u128)).unwrap().finish();
            assert_eq!(small, big, "{n}");
        }
    }

    #[test]
    fn properties() {
        arbtest::arbtest(check_round_trip::<Bovin<u8>, u8>);
        arbtest::arbtest(check_round_trip::<Bovin<u16>, u16>);
        arbtest::arbtest(check_round_trip::<Bovin<u32>, u32>);
        arbtest::arbtest(check_round_trip::<Bovin<u64>, u64>);
        arbtest::arbtest(check_round_trip::<Bovin<u128>, u128>);

        arbtest::arbtest(check_self_delimiting::<Bovin<u8>, u8>);
        arbtest::arbtest(check_self_delimiting::<Bovin<u16>, u16>);
        arbtest::arbtest(check_self_delimiting::<Bovin<u32>, u32>);
        arbtest::arbtest(check_self_delimiting::<Bovin<u64>, u64>);
        arbtest::arbtest(check_self_delimiting::<Bovin<u128>, u128>);

        arbtest::arbtest(check_order_preserving::<Bovin<u8>, u8>);
        arbtest::arbtest(check_order_preserving::<Bovin<u16>, u16>);
        arbtest::arbtest(check_order_preserving::<Bovin<u32>, u32>);
        arbtest::arbtest(check_order_preserving::<Bovin<u64>, u64>);
        arbtest::arbtest(check_order_preserving::<Bovin<u128>, u128>);
    }

    #[test]
    fn refuses_numbers_that_dont_fit() {
        let bytes = Bovin::<u32>::encode_alloc(&65536).unwrap().finish();
        let error = Bovin::<u16>::decode(&mut DecodingVec::new(bytes)).unwrap_err();
        assert_eq!(error, BovinDecodeError::Overflow);
    }

    #[test]
    fn truncated() {
        let error = Bovin::<u64>::decode(&mut DecodingVec::new([0xE8, 0x00])).unwrap_err();
        assert_eq!(
            error,
            BovinDecodeError::MissingBytes {
                expected: 3,
                remaining: 2
            }
        );
        let error = Bovin::<u64>::decode(&mut DecodingVec::new([])).unwrap_err();
        assert_eq!(error, BovinDecodeError::IncompleteMarker);
    }

    #[test]
    fn decodes_without_copying() {
        crate::test_alloc::assert_decodes_without_allocating::<Bovin<u64>>(&42);
        crate::test_alloc::assert_decodes_without_allocating::<Bovin<u64>>(&u64::MAX);
        crate::test_alloc::assert_decodes_without_allocating::<Bovin<u128>>(&u128::MAX);
    }
}
