//! Codecs of [`Uuid`]s, with the `uuid` feature.

use std::{convert::Infallible, io::Read};

use uuid::Uuid;

use crate::codec::{Decode, DecodingVec, Encode, EncodingVec, Fresh, SelfDelimiting, Text};

/// Encodes a [`Uuid`] as its 16 bytes, to be used as a key.
///
/// The bytes are the ones of [`Uuid::as_bytes`], so the keys sort like
/// [`Uuid`]s do:
/// - UUIDs version 6 and 7 are sorted by their creation time.
/// - UUIDs version 4 are random and not sorted. (like most other versions)
///
/// This codec is self-delimiting: it can be followed by other codecs in a tuple of codecs.
///
/// ```
/// use fiole::codec::{Decode, DecodingVec, Encode, UuidCodec};
/// use uuid::Uuid;
///
/// let kefir = Uuid::from_u128(0x0193_5f2a_7c00_7000_8000_0000_0000_0001);
/// let bytes = UuidCodec::encode_alloc(&kefir).unwrap().finish();
/// assert_eq!(bytes, kefir.as_bytes());
/// assert_eq!(UuidCodec::decode(&mut DecodingVec::new(bytes)).unwrap(), kefir);
/// ```
pub enum UuidCodec {}

impl SelfDelimiting for UuidCodec {}

impl Encode for UuidCodec {
    type Item = Uuid;
    type Error = Infallible;

    fn encode(
        into: EncodingVec<Fresh>,
        item: &Self::Item,
    ) -> Result<EncodingVec<Fresh>, Self::Error> {
        let mut ret = into.edit();
        ret.extend_from_slice(item.as_bytes());
        Ok(ret.make_fresh())
    }
}

impl Decode for UuidCodec {
    type Item = Uuid;
    type Error = std::io::Error;

    fn decode(bytes: &mut DecodingVec) -> Result<Self::Item, Self::Error> {
        let mut buf = [0; 16];
        bytes.read_exact(&mut buf)?;
        Ok(Uuid::from_bytes(buf))
    }
}

/// Encodes a [`Uuid`] as its hyphenated lowercase text, like `67e55044-10b1-426f-9247-bb680e5fe0c8`, through [`Text`].
///
/// It takes 36 bytes instead of the 16 of [`UuidCodec`], but can be displayed easily
/// when looking at the keyspace without codec support. The keys sort like with
/// [`UuidCodec`], since the lowercase hexadecimal digits sort like the bytes they write.
/// Decoding also accepts the other formats [`Uuid`] parses, like uppercase or without hyphens.
///
/// /!\ This codec is final: it decodes everything till the end, so it can only be the last element of a tuple of codecs. To put it anywhere else, wrap it in a [`Fixed`](crate::codec::Fixed) or a [`Terminated`](crate::codec::Terminated).
///
/// ```
/// use fiole::codec::{Decode, DecodingVec, Encode, UuidText};
/// use uuid::Uuid;
///
/// let kefir = Uuid::from_u128(0x67e5_5044_10b1_426f_9247_bb68_0e5f_e0c8);
/// let bytes = UuidText::encode_alloc(&kefir).unwrap().finish();
/// assert_eq!(bytes, b"67e55044-10b1-426f-9247-bb680e5fe0c8");
/// assert_eq!(UuidText::decode(&mut DecodingVec::new(bytes)).unwrap(), kefir);
/// ```
pub type UuidText = Text<Uuid>;

#[cfg(test)]
mod test {
    use uuid::Uuid;

    use super::{UuidCodec, UuidText};
    use crate::codec::{
        Decode, DecodingVec, check_order_preserving, check_round_trip, check_self_delimiting,
    };

    #[test]
    fn refuses_what_is_too_short() {
        let error = UuidCodec::decode(&mut DecodingVec::new(&[0; 15][..])).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::UnexpectedEof);
    }

    #[test]
    fn text_refuses_what_is_not_a_uuid() {
        assert!(UuidText::decode(&mut DecodingVec::new(b"kefir")).is_err());
    }

    #[test]
    fn round_trip() {
        arbtest::arbtest(check_round_trip::<UuidCodec, Uuid>);
        arbtest::arbtest(check_round_trip::<UuidText, Uuid>);
    }

    #[test]
    fn self_delimiting() {
        arbtest::arbtest(check_self_delimiting::<UuidCodec, Uuid>);
    }

    #[test]
    fn order_preserving() {
        arbtest::arbtest(check_order_preserving::<UuidCodec, Uuid>);
        arbtest::arbtest(check_order_preserving::<UuidText, Uuid>);
    }
}
