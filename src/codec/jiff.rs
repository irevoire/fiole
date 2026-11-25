//! Codecs of [`jiff`] types, with the `jiff` feature.

use std::{convert::Infallible, fmt, io::Read};

use jiff::{
    SignedDuration, Span, Timestamp, ZonedDateTime,
    civil::{Date, DateTime, ISOWeekDate, Time, Weekday},
    tz::Offset,
};

use crate::codec::{
    Decode, DecodingVec, Encode, EncodingVec, Fresh, OrderedI16, OrderedI32, OrderedI64,
    OrderedI128, SelfDelimiting, Text,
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
            type Error = JiffDecodeError;

            fn decode(bytes: &mut DecodingVec) -> Result<Self::Item, Self::Error> {
                let number = <$codec>::decode(bytes).map_err(JiffDecodeError::Io)?;
                Timestamp::$from_unit(number).map_err(JiffDecodeError::OutOfRange)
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

/// Encodes a [`Date`] as its year, month and day, on 4 bytes.
///
/// Decoding refuses the dates that don't exist, like February 30th.
///
/// This codec is self-delimiting: it can be followed by other codecs in a tuple of codecs.
///
/// ```
/// use fiole::codec::{Decode, DecodingVec, Encode, OrderedDate};
/// use jiff::civil::date;
///
/// let first_walk = date(2019, 6, 2);
/// let first_bath = date(2019, 6, 14);
/// let walk_bytes = OrderedDate::encode_alloc(&first_walk).unwrap().finish();
/// let bath_bytes = OrderedDate::encode_alloc(&first_bath).unwrap().finish();
/// assert_eq!(walk_bytes, [0x87, 0xE3, 6, 2]);
/// assert!(walk_bytes < bath_bytes);
/// assert_eq!(OrderedDate::decode(&mut DecodingVec::new(bath_bytes)).unwrap(), first_bath);
/// ```
pub enum OrderedDate {}

impl SelfDelimiting for OrderedDate {}

impl Encode for OrderedDate {
    type Item = Date;
    type Error = Infallible;

    fn encode(
        into: EncodingVec<Fresh>,
        item: &Self::Item,
    ) -> Result<EncodingVec<Fresh>, Self::Error> {
        let into = OrderedI16::encode(into, &item.year())?;
        let mut ret = into.edit();
        ret.extend_from_slice(&[item.month() as u8, item.day() as u8]);
        Ok(ret.make_fresh())
    }
}

impl Decode for OrderedDate {
    type Item = Date;
    type Error = JiffDecodeError;

    fn decode(bytes: &mut DecodingVec) -> Result<Self::Item, Self::Error> {
        let year = OrderedI16::decode(bytes).map_err(JiffDecodeError::Io)?;
        let mut buf = [0; 2];
        bytes.read_exact(&mut buf).map_err(JiffDecodeError::Io)?;
        let [month, day] = buf.map(|byte| byte as i8);
        Date::new(year, month, day).map_err(JiffDecodeError::OutOfRange)
    }
}

/// Encodes a [`Time`] as its hour, minute, second and nanoseconds, on 7 bytes, keeping the order of the times of day, to be used as a key.
///
/// Decoding refuses the times that don't exist, like 25:00.
///
/// This codec is self-delimiting: it can be followed by other codecs in a tuple of codecs.
///
/// ```
/// use fiole::codec::{Decode, DecodingVec, Encode, OrderedTime};
/// use jiff::civil::time;
///
/// let breakfast = time(7, 30, 0, 0);
/// let dinner = time(19, 0, 0, 0);
/// let breakfast_bytes = OrderedTime::encode_alloc(&breakfast).unwrap().finish();
/// let dinner_bytes = OrderedTime::encode_alloc(&dinner).unwrap().finish();
/// assert_eq!(breakfast_bytes, [7, 30, 0, 0, 0, 0, 0]);
/// assert!(breakfast_bytes < dinner_bytes);
/// assert_eq!(OrderedTime::decode(&mut DecodingVec::new(dinner_bytes)).unwrap(), dinner);
/// ```
pub enum OrderedTime {}

impl SelfDelimiting for OrderedTime {}

impl Encode for OrderedTime {
    type Item = Time;
    type Error = Infallible;

    fn encode(
        into: EncodingVec<Fresh>,
        item: &Self::Item,
    ) -> Result<EncodingVec<Fresh>, Self::Error> {
        let mut ret = into.edit();
        ret.extend_from_slice(&[item.hour() as u8, item.minute() as u8, item.second() as u8]);
        ret.extend_from_slice(&(item.subsec_nanosecond() as u32).to_be_bytes());
        Ok(ret.make_fresh())
    }
}

impl Decode for OrderedTime {
    type Item = Time;
    type Error = JiffDecodeError;

    fn decode(bytes: &mut DecodingVec) -> Result<Self::Item, Self::Error> {
        let mut buf = [0; 7];
        bytes.read_exact(&mut buf).map_err(JiffDecodeError::Io)?;
        let [hour, minute, second, nanos @ ..] = buf;
        let nanos = u32::from_be_bytes(nanos);
        // A number of nanoseconds too big for an `i32` is out of range anyway
        let nanos = i32::try_from(nanos).unwrap_or(i32::MAX);
        Time::new(hour as i8, minute as i8, second as i8, nanos)
            .map_err(JiffDecodeError::OutOfRange)
    }
}

/// Encodes a [`DateTime`] as its [`OrderedDate`] followed by its [`OrderedTime`], on 11 bytes, keeping the order of the datetimes, to be used as a key.
///
/// This codec uses more bytes than a timestamp and doesn't holds the timezone information. There is usually no reason to
/// use it.
///
/// This codec is self-delimiting: it can be followed by other codecs in a tuple of codecs.
///
/// ```
/// use fiole::codec::{Decode, DecodingVec, Encode, OrderedDateTime};
/// use jiff::civil::date;
///
/// let evening_walk = date(2024, 3, 9).at(18, 45, 0, 0);
/// let next_morning_walk = date(2024, 3, 10).at(7, 0, 0, 0);
/// let evening_bytes = OrderedDateTime::encode_alloc(&evening_walk).unwrap().finish();
/// let morning_bytes = OrderedDateTime::encode_alloc(&next_morning_walk).unwrap().finish();
/// assert!(evening_bytes < morning_bytes);
/// assert_eq!(OrderedDateTime::decode(&mut DecodingVec::new(morning_bytes)).unwrap(), next_morning_walk);
/// ```
pub enum OrderedDateTime {}

impl SelfDelimiting for OrderedDateTime {}

impl Encode for OrderedDateTime {
    type Item = DateTime;
    type Error = Infallible;

    fn encode(
        into: EncodingVec<Fresh>,
        item: &Self::Item,
    ) -> Result<EncodingVec<Fresh>, Self::Error> {
        let into = OrderedDate::encode(into, &item.date())?;
        OrderedTime::encode(into, &item.time())
    }
}

impl Decode for OrderedDateTime {
    type Item = DateTime;
    type Error = JiffDecodeError;

    fn decode(bytes: &mut DecodingVec) -> Result<Self::Item, Self::Error> {
        let date = OrderedDate::decode(bytes)?;
        let time = OrderedTime::decode(bytes)?;
        Ok(date.to_datetime(time))
    }
}

/// Encodes a [`SignedDuration`] as its nanoseconds, on 16 bytes, keeping the order of the durations, to be used as a key.
///
/// This codec is self-delimiting: it can be followed by other codecs in a tuple of codecs.
///
/// ```
/// use fiole::codec::{Decode, DecodingVec, Encode, OrderedSignedDuration};
/// use jiff::SignedDuration;
///
/// let quick_poop = SignedDuration::from_secs(20);
/// let long_poop = SignedDuration::from_mins(3);
/// let quick_bytes = OrderedSignedDuration::encode_alloc(&quick_poop).unwrap().finish();
/// let long_bytes = OrderedSignedDuration::encode_alloc(&long_poop).unwrap().finish();
/// assert!(quick_bytes < long_bytes);
/// assert_eq!(OrderedSignedDuration::decode(&mut DecodingVec::new(long_bytes)).unwrap(), long_poop);
/// ```
pub enum OrderedSignedDuration {}

impl SelfDelimiting for OrderedSignedDuration {}

impl Encode for OrderedSignedDuration {
    type Item = SignedDuration;
    type Error = Infallible;

    fn encode(
        into: EncodingVec<Fresh>,
        item: &Self::Item,
    ) -> Result<EncodingVec<Fresh>, Self::Error> {
        OrderedI128::encode(into, &item.as_nanos())
    }
}

impl Decode for OrderedSignedDuration {
    type Item = SignedDuration;
    type Error = JiffDecodeError;

    fn decode(bytes: &mut DecodingVec) -> Result<Self::Item, Self::Error> {
        let nanos = OrderedI128::decode(bytes).map_err(JiffDecodeError::Io)?;
        SignedDuration::try_from_nanos_i128(nanos).ok_or(JiffDecodeError::DurationOutOfRange(nanos))
    }
}

/// Encodes an [`Offset`] from UTC as its seconds, on 4 bytes, keeping the order of the offsets, to be used as a key.
///
/// This codec is self-delimiting: it can be followed by other codecs in a tuple of codecs.
///
/// ```
/// use fiole::codec::{Decode, DecodingVec, Encode, OrderedOffset};
/// use jiff::tz::offset;
///
/// let new_york = offset(-5);
/// let paris = offset(1);
/// let new_york_bytes = OrderedOffset::encode_alloc(&new_york).unwrap().finish();
/// let paris_bytes = OrderedOffset::encode_alloc(&paris).unwrap().finish();
/// assert!(new_york_bytes < paris_bytes);
/// assert_eq!(OrderedOffset::decode(&mut DecodingVec::new(paris_bytes)).unwrap(), paris);
/// ```
pub enum OrderedOffset {}

impl SelfDelimiting for OrderedOffset {}

impl Encode for OrderedOffset {
    type Item = Offset;
    type Error = Infallible;

    fn encode(
        into: EncodingVec<Fresh>,
        item: &Self::Item,
    ) -> Result<EncodingVec<Fresh>, Self::Error> {
        OrderedI32::encode(into, &item.seconds())
    }
}

impl Decode for OrderedOffset {
    type Item = Offset;
    type Error = JiffDecodeError;

    fn decode(bytes: &mut DecodingVec) -> Result<Self::Item, Self::Error> {
        let seconds = OrderedI32::decode(bytes).map_err(JiffDecodeError::Io)?;
        Offset::from_seconds(seconds).map_err(JiffDecodeError::OutOfRange)
    }
}

/// Encodes a [`Weekday`] on 1 byte, from 1 for Monday to 7 for Sunday, so the days sort from Monday to Sunday.
///
/// This codec is self-delimiting: it can be followed by other codecs in a tuple of codecs.
///
/// ```
/// use fiole::codec::{Decode, DecodingVec, Encode, OrderedWeekday};
/// use jiff::civil::Weekday;
///
/// let bath_day = OrderedWeekday::encode_alloc(&Weekday::Sunday).unwrap().finish();
/// assert_eq!(bath_day, [7]);
/// assert_eq!(OrderedWeekday::decode(&mut DecodingVec::new(bath_day)).unwrap(), Weekday::Sunday);
/// ```
pub enum OrderedWeekday {}

impl SelfDelimiting for OrderedWeekday {}

impl Encode for OrderedWeekday {
    type Item = Weekday;
    type Error = Infallible;

    fn encode(
        into: EncodingVec<Fresh>,
        item: &Self::Item,
    ) -> Result<EncodingVec<Fresh>, Self::Error> {
        let mut ret = into.edit();
        ret.push(item.to_monday_one_offset() as u8);
        Ok(ret.make_fresh())
    }
}

impl Decode for OrderedWeekday {
    type Item = Weekday;
    type Error = JiffDecodeError;

    fn decode(bytes: &mut DecodingVec) -> Result<Self::Item, Self::Error> {
        let mut buf = [0; 1];
        bytes.read_exact(&mut buf).map_err(JiffDecodeError::Io)?;
        Weekday::from_monday_one_offset(buf[0] as i8).map_err(JiffDecodeError::OutOfRange)
    }
}

/// Encodes an [`ISOWeekDate`] as its year, week and [`OrderedWeekday`], on 4 bytes, keeping the order of the dates, to be used as a key.
///
/// Decoding refuses the week dates that don't exist, like the 53rd week of a year that has 52.
///
/// This codec is self-delimiting: it can be followed by other codecs in a tuple of codecs.
///
/// ```
/// use fiole::codec::{Decode, DecodingVec, Encode, OrderedISOWeekDate};
/// use jiff::civil::{ISOWeekDate, Weekday};
///
/// let vet = ISOWeekDate::new(2024, 9, Weekday::Friday).unwrap();
/// let groomer = ISOWeekDate::new(2024, 10, Weekday::Monday).unwrap();
/// let vet_bytes = OrderedISOWeekDate::encode_alloc(&vet).unwrap().finish();
/// let groomer_bytes = OrderedISOWeekDate::encode_alloc(&groomer).unwrap().finish();
/// assert_eq!(vet_bytes, [0x87, 0xE8, 9, 5]);
/// assert!(vet_bytes < groomer_bytes);
/// assert_eq!(OrderedISOWeekDate::decode(&mut DecodingVec::new(groomer_bytes)).unwrap(), groomer);
/// ```
pub enum OrderedISOWeekDate {}

impl SelfDelimiting for OrderedISOWeekDate {}

impl Encode for OrderedISOWeekDate {
    type Item = ISOWeekDate;
    type Error = Infallible;

    fn encode(
        into: EncodingVec<Fresh>,
        item: &Self::Item,
    ) -> Result<EncodingVec<Fresh>, Self::Error> {
        let into = OrderedI16::encode(into, &item.year())?;
        let mut ret = into.edit();
        ret.push(item.week() as u8);
        OrderedWeekday::encode(ret.make_fresh(), &item.weekday())
    }
}

impl Decode for OrderedISOWeekDate {
    type Item = ISOWeekDate;
    type Error = JiffDecodeError;

    fn decode(bytes: &mut DecodingVec) -> Result<Self::Item, Self::Error> {
        let year = OrderedI16::decode(bytes).map_err(JiffDecodeError::Io)?;
        let mut buf = [0; 1];
        bytes.read_exact(&mut buf).map_err(JiffDecodeError::Io)?;
        let weekday = OrderedWeekday::decode(bytes)?;
        ISOWeekDate::new(year, buf[0] as i8, weekday).map_err(JiffDecodeError::OutOfRange)
    }
}

/// Encodes a [`Span`] in the ISO 8601 format, like `P1Y2M3DT4H`, through [`Text`].
///
/// A span has no single order: one month is more or less than 30 days depending
/// on the month, so this codec doesn't keep any order, only the value.
///
/// /!\ This codec is final: it decodes everything till the end, so it can only be the last element of a tuple of codecs. To put it anywhere else, wrap it in a [`SizedCodec`](crate::codec::SizedCodec) or a [`Terminated`](crate::codec::Terminated).
///
/// ```
/// use fiole::codec::{Decode, DecodingVec, Encode, SpanText};
/// use jiff::ToSpan;
///
/// let between_two_baths = 2.weeks().days(3);
/// let bytes = SpanText::encode_alloc(&between_two_baths).unwrap().finish();
/// assert_eq!(bytes, b"P2W3D");
/// let decoded = SpanText::decode(&mut DecodingVec::new(bytes)).unwrap();
/// assert_eq!(decoded.fieldwise(), between_two_baths);
/// ```
pub type SpanText = Text<Span>;

/// Encodes a [`ZonedDateTime`] as its RFC 9557 text, like `2024-06-02T08:00:00+02:00[Europe/Paris]`, through [`Text`].
///
/// The keys are sorted by their text, not by their instant. To sort by
/// instant, encode its [`Timestamp`] with one of the timestamp codecs, like
/// [`TimestampMicros`], and keep its time zone next to it.
///
/// Decoding a time zone name like `Europe/Paris` needs a time zone database:
/// enable one of jiff's `tzdb-*` features.
///
/// /!\ This codec is final: it decodes everything till the end, so it can only be the last element of a tuple of codecs. To put it anywhere else, wrap it in a [`SizedCodec`](crate::codec::SizedCodec) or a [`Terminated`](crate::codec::Terminated).
///
/// ```
/// use fiole::codec::{Decode, DecodingVec, Encode, ZonedDateTimeText};
/// use jiff::ZonedDateTime;
///
/// let morning_walk: ZonedDateTime = "2024-06-02T08:00:00+02:00[+02:00]".parse().unwrap();
/// let bytes = ZonedDateTimeText::encode_alloc(&morning_walk).unwrap().finish();
/// assert_eq!(bytes, b"2024-06-02T08:00:00+02:00[+02:00]");
/// assert_eq!(ZonedDateTimeText::decode(&mut DecodingVec::new(bytes)).unwrap(), morning_walk);
/// ```
pub type ZonedDateTimeText = Text<ZonedDateTime>;

/// Why a jiff type couldn't be decoded.
#[derive(Debug)]
pub enum JiffDecodeError {
    /// There aren't enough bytes left.
    Io(std::io::Error),
    /// The bytes don't describe a value jiff represents, like a time out of its range or February 30th.
    OutOfRange(jiff::Error),
    /// The number of nanoseconds is too big for a [`SignedDuration`].
    DurationOutOfRange(i128),
}

impl fmt::Display for JiffDecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            JiffDecodeError::Io(error) => write!(f, "the value can't be read: {error}"),
            JiffDecodeError::OutOfRange(error) => write!(f, "the value is out of range: {error}"),
            JiffDecodeError::DurationOutOfRange(nanos) => {
                write!(
                    f,
                    "{nanos} nanoseconds is out of the range of a signed duration"
                )
            }
        }
    }
}

impl std::error::Error for JiffDecodeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            JiffDecodeError::Io(error) => Some(error),
            JiffDecodeError::OutOfRange(error) => Some(error),
            JiffDecodeError::DurationOutOfRange(_) => None,
        }
    }
}

#[cfg(test)]
mod test {
    use arbitrary::{Arbitrary, Unstructured};
    use jiff::{
        SignedDuration, Timestamp,
        civil::{Date, DateTime, ISOWeekDate, Time, Weekday, date, time},
        tz::{Offset, offset},
    };

    use super::{
        JiffDecodeError, OrderedDate, OrderedDateTime, OrderedISOWeekDate, OrderedOffset,
        OrderedSignedDuration, OrderedTime, OrderedWeekday, TimestampMicros, TimestampMillis,
        TimestampNanos, TimestampSeconds,
    };
    use crate::codec::{
        Decode, DecodingVec, Encode, OrderedI32, OrderedI64, OrderedI128, check_order_preserving,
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
        assert!(matches!(error, JiffDecodeError::OutOfRange(_)), "{error}");
        let error = TimestampSeconds::decode(&mut DecodingVec::new(vec![0x80])).unwrap_err();
        assert!(matches!(error, JiffDecodeError::Io(_)), "{error}");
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

    #[test]
    fn civil_exact_encoding() {
        let bytes = OrderedDate::encode_alloc(&date(-1, 12, 31))
            .unwrap()
            .finish();
        assert_eq!(bytes, [0x7F, 0xFF, 12, 31]);
        let bytes = OrderedTime::encode_alloc(&time(23, 59, 59, 999_999_999))
            .unwrap()
            .finish();
        assert_eq!(bytes, [23, 59, 59, 0x3B, 0x9A, 0xC9, 0xFF]);
        let bytes = OrderedDateTime::encode_alloc(&date(1970, 1, 1).at(0, 0, 0, 1))
            .unwrap()
            .finish();
        assert_eq!(bytes, [0x87, 0xB2, 1, 1, 0, 0, 0, 0, 0, 0, 1]);
    }

    #[test]
    fn weekdays_sort_from_monday_to_sunday() {
        let mut weekday = Weekday::Monday;
        for expected in 1..=7 {
            let bytes = OrderedWeekday::encode_alloc(&weekday).unwrap().finish();
            assert_eq!(bytes, [expected]);
            weekday = weekday.next();
        }
    }

    #[test]
    fn signed_duration_and_offset_exact_encoding() {
        let bytes = OrderedSignedDuration::encode_alloc(&SignedDuration::from_nanos(-1))
            .unwrap()
            .finish();
        assert_eq!(
            bytes,
            [
                0x7F, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
                0xFF, 0xFF
            ]
        );
        let bytes = OrderedOffset::encode_alloc(&offset(-1)).unwrap().finish();
        assert_eq!(bytes, (-3600i32 as u32 ^ 0x8000_0000).to_be_bytes());
    }

    #[test]
    fn refuses_values_that_do_not_exist() {
        fn out_of_range<T: std::fmt::Debug>(result: Result<T, JiffDecodeError>) {
            let error = result.unwrap_err();
            assert!(matches!(error, JiffDecodeError::OutOfRange(_)), "{error}");
        }
        let decode = |bytes: &[u8]| DecodingVec::new(bytes);
        // February 30th
        out_of_range(OrderedDate::decode(&mut decode(&[0x87, 0xE8, 2, 30])));
        // A month that looks negative once read back as an `i8`
        out_of_range(OrderedDate::decode(&mut decode(&[0x87, 0xE8, 200, 1])));
        // 24:00
        out_of_range(OrderedTime::decode(&mut decode(&[24, 0, 0, 0, 0, 0, 0])));
        // A billion nanoseconds and more
        out_of_range(OrderedTime::decode(&mut decode(&[
            0, 0, 0, 0x3B, 0x9A, 0xCA, 0x00,
        ])));
        out_of_range(OrderedTime::decode(&mut decode(&[
            0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF,
        ])));
        out_of_range(OrderedWeekday::decode(&mut decode(&[0])));
        out_of_range(OrderedWeekday::decode(&mut decode(&[8])));
        // 2024 only has 52 ISO weeks
        out_of_range(OrderedISOWeekDate::decode(&mut decode(&[
            0x87, 0xE8, 53, 1,
        ])));
        let bytes = OrderedI32::encode_alloc(&(26 * 3600)).unwrap().finish();
        out_of_range(OrderedOffset::decode(&mut DecodingVec::new(bytes)));

        let bytes = OrderedI128::encode_alloc(&i128::MAX).unwrap().finish();
        let error = OrderedSignedDuration::decode(&mut DecodingVec::new(bytes)).unwrap_err();
        assert!(
            matches!(error, JiffDecodeError::DurationOutOfRange(i128::MAX)),
            "{error}"
        );

        let error = OrderedDateTime::decode(&mut decode(&[0x87, 0xE8, 1, 1, 0])).unwrap_err();
        assert!(matches!(error, JiffDecodeError::Io(_)), "{error}");
    }

    #[test]
    fn other_types_round_trip() {
        arbtest::arbtest(check_round_trip::<OrderedDate, Date>);
        arbtest::arbtest(check_round_trip::<OrderedTime, Time>);
        arbtest::arbtest(check_round_trip::<OrderedDateTime, DateTime>);
        arbtest::arbtest(check_round_trip::<OrderedSignedDuration, SignedDuration>);
        arbtest::arbtest(check_round_trip::<OrderedOffset, Offset>);
        arbtest::arbtest(check_round_trip::<OrderedWeekday, Weekday>);
        arbtest::arbtest(check_round_trip::<OrderedISOWeekDate, ISOWeekDate>);
    }

    #[test]
    fn other_types_are_self_delimiting() {
        arbtest::arbtest(check_self_delimiting::<OrderedDate, Date>);
        arbtest::arbtest(check_self_delimiting::<OrderedTime, Time>);
        arbtest::arbtest(check_self_delimiting::<OrderedDateTime, DateTime>);
        arbtest::arbtest(check_self_delimiting::<OrderedSignedDuration, SignedDuration>);
        arbtest::arbtest(check_self_delimiting::<OrderedOffset, Offset>);
        arbtest::arbtest(check_self_delimiting::<OrderedWeekday, Weekday>);
        arbtest::arbtest(check_self_delimiting::<OrderedISOWeekDate, ISOWeekDate>);
    }

    #[test]
    fn other_types_are_order_preserving() {
        arbtest::arbtest(check_order_preserving::<OrderedDate, Date>);
        arbtest::arbtest(check_order_preserving::<OrderedTime, Time>);
        arbtest::arbtest(check_order_preserving::<OrderedDateTime, DateTime>);
        arbtest::arbtest(check_order_preserving::<OrderedSignedDuration, SignedDuration>);
        arbtest::arbtest(check_order_preserving::<OrderedOffset, Offset>);
        arbtest::arbtest(check_order_preserving::<OrderedISOWeekDate, ISOWeekDate>);
        // `Weekday` isn't `Ord`, `weekdays_sort_from_monday_to_sunday` covers it
    }
}
