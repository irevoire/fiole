//! Codecs of [`jiff`] types, with the `jiff` feature.

use std::fmt;

use jiff::Timestamp;

use crate::codec::{
    Decode, DecodingVec, Encode, EncodingVec, Fresh, OrderedI64, OrderedI128, SelfDelimiting,
};

macro_rules! define_timestamp {
    ($name:ident, $unit:literal, $codec:ty, $bytes:literal, $as_unit:ident, $from_unit:ident) => {
        #[doc = concat!("Encodes a [`Timestamp`] as its ", $unit, "s since the Unix epoch, on ", $bytes, " bytes, keeping the order of the times, to be used as a key.")]
        ///
        #[doc = concat!("The number of ", $unit, "s is written with [`", stringify!($codec), "`]: big-endian with its sign bit flipped,")]
        /// so the times before the epoch sort before the ones after it.
        ///
        #[doc = concat!("Everything more precise than a ", $unit, " is dropped the same way [`Timestamp::", stringify!($as_unit), "`] does:")]
        /// encoding can't fail, but a time read back may be earlier than the one
        /// written. Two times that differ only by less than that encode the same.
        ///
        /// This codec is self-delimiting: it can be followed by other codecs in a tuple of codecs.
        ///
        /// ```
        /// use fiole::codec::{Decode, DecodingVec, Encode, TimestampMicros};
        /// use jiff::Timestamp;
        ///
        /// let before: Timestamp = "1969-12-31T23:59:59Z".parse().unwrap();
        /// let after: Timestamp = "2024-01-01T00:00:00.000001Z".parse().unwrap();
        /// let before_bytes = TimestampMicros::encode_alloc(&before).unwrap().finish();
        /// let after_bytes = TimestampMicros::encode_alloc(&after).unwrap().finish();
        /// assert!(before_bytes < after_bytes);
        /// assert_eq!(TimestampMicros::decode(&mut DecodingVec::new(after_bytes)).unwrap(), after);
        /// ```
        pub enum $name {}

        impl SelfDelimiting for $name {}

        impl Encode for $name {
            type Item = Timestamp;
            type Error = <$codec as Encode>::Error;

            fn encode(
                into: EncodingVec<Fresh>,
                item: &Self::Item,
            ) -> Result<EncodingVec<Fresh>, Self::Error> {
                <$codec>::encode(into, &item.$as_unit())
            }
        }

        impl Decode for $name {
            type Item = Timestamp;
            type Error = TimestampDecodeError;

            fn decode(bytes: &mut DecodingVec) -> Result<Self::Item, Self::Error> {
                let number = <$codec>::decode(bytes).map_err(TimestampDecodeError::Io)?;
                Timestamp::$from_unit(number).map_err(TimestampDecodeError::OutOfRange)
            }
        }
    };
}

define_timestamp!(
    TimestampSeconds,
    "second",
    OrderedI64,
    "8",
    as_second,
    from_second
);
define_timestamp!(
    TimestampMillis,
    "millisecond",
    OrderedI64,
    "8",
    as_millisecond,
    from_millisecond
);
define_timestamp!(
    TimestampMicros,
    "microsecond",
    OrderedI64,
    "8",
    as_microsecond,
    from_microsecond
);
define_timestamp!(
    TimestampNanos,
    "nanosecond",
    OrderedI128,
    "16",
    as_nanosecond,
    from_nanosecond
);

/// Why a [`Timestamp`] couldn't be decoded.
#[derive(Debug)]
pub enum TimestampDecodeError {
    /// There aren't enough bytes left for the number.
    Io(std::io::Error),
    /// The number is out of the range of the times jiff represents.
    OutOfRange(jiff::Error),
}

impl fmt::Display for TimestampDecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TimestampDecodeError::Io(error) => write!(f, "the timestamp can't be read: {error}"),
            TimestampDecodeError::OutOfRange(error) => {
                write!(f, "the timestamp is out of range: {error}")
            }
        }
    }
}

impl std::error::Error for TimestampDecodeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            TimestampDecodeError::Io(error) => Some(error),
            TimestampDecodeError::OutOfRange(error) => Some(error),
        }
    }
}

#[cfg(test)]
mod test {
    use arbitrary::{Arbitrary, Unstructured};
    use jiff::Timestamp;

    use super::{
        TimestampDecodeError, TimestampMicros, TimestampMillis, TimestampNanos, TimestampSeconds,
    };
    use crate::codec::{
        Decode, DecodingVec, Encode, OrderedI64, check_order_preserving,
        check_order_preserving_with, check_round_trip, check_round_trip_with,
        check_self_delimiting, check_self_delimiting_with,
    };

    /// Any time jiff represents, in whole microseconds.
    /// Anything finer is dropped by [`TimestampMicros`].
    fn micros(u: &mut Unstructured) -> arbitrary::Result<Timestamp> {
        let time = Timestamp::arbitrary(u)?;
        Ok(Timestamp::from_microsecond(time.as_microsecond()).unwrap())
    }

    /// Any time jiff represents, in whole milliseconds.
    /// Anything finer is dropped by [`TimestampMillis`].
    fn millis(u: &mut Unstructured) -> arbitrary::Result<Timestamp> {
        let time = Timestamp::arbitrary(u)?;
        Ok(Timestamp::from_millisecond(time.as_millisecond()).unwrap())
    }

    /// Any time jiff represents, in whole seconds.
    /// Anything finer is dropped by [`TimestampSeconds`].
    fn seconds(u: &mut Unstructured) -> arbitrary::Result<Timestamp> {
        let time = Timestamp::arbitrary(u)?;
        Ok(Timestamp::from_second(time.as_second()).unwrap())
    }

    #[test]
    fn exact_encoding() {
        let encode = |time: &str| {
            let time: Timestamp = time.parse().unwrap();
            TimestampMicros::encode_alloc(&time).unwrap().finish()
        };
        assert_eq!(encode("1970-01-01T00:00:00Z"), [0x80, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(
            encode("1970-01-01T00:00:00.000001Z"),
            [0x80, 0, 0, 0, 0, 0, 0, 1]
        );
        assert_eq!(
            encode("1969-12-31T23:59:59.999999Z"),
            [0x7F, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF]
        );
    }

    #[test]
    fn drops_what_is_more_precise_than_its_unit() {
        let time: Timestamp = "2024-01-01T00:00:00.123456789Z".parse().unwrap();
        let read_back =
            |bytes: Vec<u8>| TimestampMicros::decode(&mut DecodingVec::new(bytes)).unwrap();
        let bytes = TimestampMicros::encode_alloc(&time).unwrap().finish();
        assert_eq!(
            read_back(bytes),
            "2024-01-01T00:00:00.123456Z".parse().unwrap()
        );
    }

    #[test]
    fn refuses_what_jiff_cannot_represent() {
        let bytes = OrderedI64::encode_alloc(&i64::MAX).unwrap().finish();
        let error = TimestampSeconds::decode(&mut DecodingVec::new(bytes)).unwrap_err();
        assert!(
            matches!(error, TimestampDecodeError::OutOfRange(_)),
            "{error}"
        );
        let error = TimestampSeconds::decode(&mut DecodingVec::new(vec![0x80])).unwrap_err();
        assert!(matches!(error, TimestampDecodeError::Io(_)), "{error}");
    }

    #[test]
    fn round_trip() {
        arbtest::arbtest(|u| check_round_trip_with::<TimestampSeconds, _>(u, seconds));
        arbtest::arbtest(|u| check_round_trip_with::<TimestampMillis, _>(u, millis));
        arbtest::arbtest(|u| check_round_trip_with::<TimestampMicros, _>(u, micros));
        arbtest::arbtest(check_round_trip::<TimestampNanos, Timestamp>);
    }

    #[test]
    fn self_delimiting() {
        arbtest::arbtest(|u| check_self_delimiting_with::<TimestampSeconds, _>(u, seconds));
        arbtest::arbtest(|u| check_self_delimiting_with::<TimestampMillis, _>(u, millis));
        arbtest::arbtest(|u| check_self_delimiting_with::<TimestampMicros, _>(u, micros));
        arbtest::arbtest(check_self_delimiting::<TimestampNanos, Timestamp>);
    }

    #[test]
    fn order_preserving() {
        arbtest::arbtest(check_order_preserving::<TimestampNanos, Timestamp>);
        // In whole units, two times within the same unit encode the same.
        arbtest::arbtest(|u| check_order_preserving_with::<TimestampMicros, _>(u, micros));
        arbtest::arbtest(|u| check_order_preserving_with::<TimestampMillis, _>(u, millis));
        arbtest::arbtest(|u| check_order_preserving_with::<TimestampSeconds, _>(u, seconds));
    }
}
