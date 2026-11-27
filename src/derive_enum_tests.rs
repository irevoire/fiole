//! `#[derive(Fiole)]` on an enum, from the point of view of its users: a
//! variant is written as its discriminant, with the tag codec of the enum.

use std::convert::Infallible;
use std::fmt::Debug;

use arbitrary::Arbitrary;
use byteorder::BigEndian;

use crate::codec::{
    check_order_preserving, check_round_trip, check_self_delimiting, Decode, DecodingVec, Encode,
    EnumError2, EnumError3, OrderedI32, SelfDelimiting, VarU64, VarUintDecodeError, U16, U8,
};
use crate::Fiole;

/// The bytes of `item` as `C` writes them.
fn encoded<C: Encode<Error: Debug>>(item: &C::Item) -> Vec<u8> {
    C::encode_alloc(item).unwrap().finish()
}

fn decoded<C: Decode<Error: Debug>>(bytes: &[u8]) -> C::Item {
    let mut bytes = DecodingVec::new(bytes);
    let item = C::decode(&mut bytes).unwrap();
    assert!(bytes.is_empty(), "the bytes weren't all read");
    item
}

fn assert_self_delimiting<C: SelfDelimiting>() {}

/// What Kefir did, tagged with the `VarU64` codec by default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Arbitrary, Fiole)]
enum Event {
    Pooped = 0,
    Drooled = 1,
    Ate = 300,
}

#[test]
fn a_variant_is_written_as_its_discriminant() {
    assert_eq!(encoded::<Event>(&Event::Pooped), encoded::<VarU64>(&0));
    assert_eq!(encoded::<Event>(&Event::Drooled), encoded::<VarU64>(&1));
    assert_eq!(encoded::<Event>(&Event::Ate), encoded::<VarU64>(&300));
    for event in [Event::Pooped, Event::Drooled, Event::Ate] {
        assert_eq!(decoded::<Event>(&encoded::<Event>(&event)), event);
    }
}

fn assert_errors<C: Encode<Error = E> + Decode<Error = D>, E, D>() {}

#[test]
fn its_errors_are_an_enum_error() {
    // The error of the tag codec, then `Infallible` for each variant without fields
    assert_errors::<
        Event,
        EnumError3<Infallible, Infallible, Infallible, Infallible>,
        EnumError3<VarUintDecodeError, Infallible, Infallible, Infallible>,
    >();
    let error = Event::decode(&mut DecodingVec::new(b"")).unwrap_err();
    assert!(matches!(error, EnumError3::Tag(_)));
}

#[test]
fn an_unknown_tag_is_an_error_with_its_bytes() {
    let mut bytes = DecodingVec::new(b"\x02 the rest");
    let error = Event::decode(&mut bytes).unwrap_err();
    assert!(matches!(&error, EnumError3::UnknownTag(tag) if **tag == *b"\x02"));
    insta::assert_snapshot!(error.to_string(), @r#"no variant has the tag b"\x02""#);
}

/// Where Kefir was shaved, tagged with a codec of the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Arbitrary, Fiole)]
#[fiole(tag = U16<BigEndian>)]
enum Shaved {
    Belly = 7,
    Paws = 256,
}

#[test]
fn the_tag_codec_writes_the_discriminant() {
    assert_eq!(encoded::<Shaved>(&Shaved::Belly), b"\x00\x07");
    assert_eq!(encoded::<Shaved>(&Shaved::Paws), b"\x01\x00");
    assert_errors::<
        Shaved,
        EnumError2<Infallible, Infallible, Infallible>,
        EnumError2<std::io::Error, Infallible, Infallible>,
    >();
    let error = Shaved::decode(&mut DecodingVec::new(b"\x07")).unwrap_err();
    assert!(matches!(error, EnumError2::Tag(_)));
}

/// Negative discriminants, with a tag codec that writes them in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Arbitrary, Fiole)]
#[fiole(tag = OrderedI32)]
enum Mood {
    Grumpy = -1,
    Calm = 0,
    Playful = 1,
}

#[test]
fn enums_are_self_delimiting() {
    assert_self_delimiting::<Event>();
    let bytes = <(Event, U8)>::encode_alloc(&(Event::Ate, 7))
        .unwrap()
        .finish();
    assert_eq!(decoded::<(Event, U8)>(&bytes), (Event::Ate, 7));
}

#[test]
fn enums_survive_a_round_trip() {
    arbtest::arbtest(check_round_trip::<Event, Event>);
    arbtest::arbtest(check_self_delimiting::<Event, Event>);
    arbtest::arbtest(check_self_delimiting::<Shaved, Shaved>);
    arbtest::arbtest(check_self_delimiting::<Mood, Mood>);
}

#[test]
fn enums_sort_like_their_discriminants_with_an_ordered_tag() {
    arbtest::arbtest(check_order_preserving::<Event, Event>);
    arbtest::arbtest(check_order_preserving::<Shaved, Shaved>);
    arbtest::arbtest(check_order_preserving::<Mood, Mood>);
}
