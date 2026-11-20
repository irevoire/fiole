use roaring::{RoaringBitmap, RoaringTreemap};

use crate::codec::{Decode, DecodingVec, Encode, EncodingVec, Fresh, SelfDelimiting};

/// Encode a roaring bitmap with [the standard on-disk format](https://github.com/RoaringBitmap/RoaringFormatSpec).
///
/// This codec is self-delimiting: it can be followed by other codecs in a tuple of codecs.
pub enum RoaringBitmapCodec {}

impl SelfDelimiting for RoaringBitmapCodec {}

impl Encode for RoaringBitmapCodec {
    type Item = RoaringBitmap;
    type Error = std::io::Error;

    fn encode(
        into: EncodingVec<Fresh>,
        item: &Self::Item,
    ) -> Result<EncodingVec<Fresh>, Self::Error> {
        let mut ret = into.edit();
        // Computing the size is cheap, and avoids growing the buffer several times
        ret.reserve(item.serialized_size());
        item.serialize_into(&mut ret)?;
        Ok(ret.make_fresh())
    }
}

impl Decode for RoaringBitmapCodec {
    type Item = RoaringBitmap;
    type Error = std::io::Error;

    fn decode(bytes: &mut DecodingVec) -> Result<Self::Item, Self::Error> {
        RoaringBitmap::deserialize_from(bytes)
    }
}

/// Encode a roaring treemap with [the standard on-disk format](https://github.com/RoaringBitmap/RoaringFormatSpec).
///
/// This codec is self-delimiting: it can be followed by other codecs in a tuple of codecs.
pub enum RoaringTreemapCodec {}

impl SelfDelimiting for RoaringTreemapCodec {}

impl Encode for RoaringTreemapCodec {
    type Item = RoaringTreemap;
    type Error = std::io::Error;

    fn encode(
        into: EncodingVec<Fresh>,
        item: &Self::Item,
    ) -> Result<EncodingVec<Fresh>, Self::Error> {
        let mut ret = into.edit();
        // Computing the size is cheap, and avoids growing the buffer several times
        ret.reserve(item.serialized_size());
        item.serialize_into(&mut ret)?;
        Ok(ret.make_fresh())
    }
}

impl Decode for RoaringTreemapCodec {
    type Item = RoaringTreemap;
    type Error = std::io::Error;

    fn decode(bytes: &mut DecodingVec) -> Result<Self::Item, Self::Error> {
        RoaringTreemap::deserialize_from(bytes)
    }
}

#[cfg(test)]
mod test {
    use roaring::{RoaringBitmap, RoaringTreemap};

    use crate::codec::{Decode, Encode, RoaringBitmapCodec, RoaringTreemapCodec};

    #[test]
    fn encode_and_decode_bitmap() {
        let bitmap = RoaringBitmap::from_iter(&[1, 2, 3, 5, 2058, 2064, 2080, 2090]);
        let mut roaring_bytes = Vec::new();
        bitmap.serialize_into(&mut roaring_bytes).unwrap();
        let roaring_deserialized =
            RoaringBitmap::deserialize_from(&mut roaring_bytes.as_slice()).unwrap();

        let codec_bytes = RoaringBitmapCodec::encode_alloc(&bitmap)
            .unwrap()
            .into_fjall_slice();
        assert_eq!(&codec_bytes, &roaring_bytes);

        let codec_deserialized = RoaringBitmapCodec::decode(&mut codec_bytes.into()).unwrap();

        assert_eq!(codec_deserialized, roaring_deserialized);
        assert_eq!(codec_deserialized, bitmap);
    }

    #[test]
    fn encode_and_decode_treemap() {
        let bitmap = RoaringTreemap::from_iter(&[1, 2, 3, 5, 2058, 2064, 2080, 2090]);
        let mut roaring_bytes = Vec::new();
        bitmap.serialize_into(&mut roaring_bytes).unwrap();
        let roaring_deserialized =
            RoaringTreemap::deserialize_from(&mut roaring_bytes.as_slice()).unwrap();

        let codec_bytes = RoaringTreemapCodec::encode_alloc(&bitmap)
            .unwrap()
            .into_fjall_slice();
        assert_eq!(&codec_bytes, &roaring_bytes);

        let codec_deserialized = RoaringTreemapCodec::decode(&mut codec_bytes.into()).unwrap();

        assert_eq!(codec_deserialized, roaring_deserialized);
        assert_eq!(codec_deserialized, bitmap);
    }

    #[test]
    fn self_delimiting() {
        use crate::codec::check_self_delimiting_with;

        arbtest::arbtest(|u| {
            check_self_delimiting_with::<RoaringBitmapCodec, _>(u, |u| {
                Ok(u.arbitrary::<Vec<u32>>()?
                    .into_iter()
                    .collect::<RoaringBitmap>())
            })
        });
        arbtest::arbtest(|u| {
            check_self_delimiting_with::<RoaringTreemapCodec, _>(u, |u| {
                Ok(u.arbitrary::<Vec<u64>>()?
                    .into_iter()
                    .collect::<RoaringTreemap>())
            })
        });
    }
}
