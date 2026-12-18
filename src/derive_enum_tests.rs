//! `#[derive(Fiole)]` on an enum, from the point of view of its users.
//! We starts by writting the discriminant with the `tag` codec of the whole enum.
//! Then, the content of the variant is written like it would be written from a struct.

use std::convert::Infallible;
use std::fmt::Debug;
use std::marker::PhantomData;

use arbitrary::Arbitrary;
use byteorder::BigEndian;
use byteview::StrView;

use crate::codec::{
    check_order_preserving, check_round_trip, check_self_delimiting, Bovin, BovinDecodeError,
    Decode, DecodingVec, Encode, EnumError2, EnumError3, EnumError4, OrderedI32, OrderedU32,
    SelfDelimiting, SizedCodec, Str, Terminated, Text, TextDecodeError, TupleError2,
    UnknownTagError, U16, U8,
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

/// Whether `C` is self-delimiting, to also check when it isn't: the
/// inherent const only exists when it is, and wins over the one of the trait.
macro_rules! is_self_delimiting {
    ($codec:ty) => {
        <IsSelfDelimiting<$codec>>::IS
    };
}

struct IsSelfDelimiting<C: ?Sized>(PhantomData<C>);

trait NotSelfDelimiting {
    const IS: bool = false;
}

impl<C: ?Sized> NotSelfDelimiting for IsSelfDelimiting<C> {}

impl<C: SelfDelimiting + ?Sized> IsSelfDelimiting<C> {
    const IS: bool = true;
}

/// What Kefir did, tagged with the `Bovin<u64>` codec by default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Arbitrary, Fiole)]
enum Event {
    Pooped = 0,
    Drooled = 1,
    Ate = 300,
}

#[test]
fn a_variant_is_written_as_its_discriminant() {
    assert_eq!(encoded::<Event>(&Event::Pooped), encoded::<Bovin<u64>>(&0));
    assert_eq!(encoded::<Event>(&Event::Drooled), encoded::<Bovin<u64>>(&1));
    assert_eq!(encoded::<Event>(&Event::Ate), encoded::<Bovin<u64>>(&300));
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
        EnumError3<BovinDecodeError, Infallible, Infallible, Infallible>,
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

/// What the keyspace of Kefir is made of
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Arbitrary, Fiole)]
#[repr(u8)]
enum Key {
    Version = 0,
    User(#[fiole(codec = OrderedU32)] u32) = 1,
    Meal {
        #[fiole(codec = OrderedU32)]
        at: u32,
        #[fiole(codec = U8)]
        bowls: u8,
    } = 2,
    Note(#[fiole(codec = Text<String>)] String) = 3,
}

#[test]
fn a_variant_is_written_as_its_tag_then_its_fields() {
    assert_eq!(encoded::<Key>(&Key::Version), b"\x00");
    assert_eq!(
        encoded::<Key>(&Key::User(7)),
        encoded::<(Bovin<u64>, OrderedU32)>(&(1, 7))
    );
    assert_eq!(
        encoded::<Key>(&Key::Meal { at: 1800, bowls: 2 }),
        encoded::<(Bovin<u64>, OrderedU32, U8)>(&(2, 1800, 2))
    );
    assert_eq!(
        encoded::<Key>(&Key::Note("drools a lot".to_string())),
        b"\x03drools a lot"
    );
    for key in [
        Key::Version,
        Key::User(7),
        Key::Meal { at: 1800, bowls: 2 },
        Key::Note("drools a lot".to_string()),
    ] {
        assert_eq!(decoded::<Key>(&encoded::<Key>(&key)), key);
    }
}

#[test]
fn the_error_of_a_variant_is_the_one_of_its_fields() {
    assert_errors::<
        Key,
        EnumError4<
            Infallible,
            Infallible,
            Infallible,
            TupleError2<Infallible, Infallible>,
            Infallible,
        >,
        EnumError4<
            BovinDecodeError,
            Infallible,
            std::io::Error,
            TupleError2<std::io::Error, std::io::Error>,
            TextDecodeError<Infallible>,
        >,
    >();
    // A meal cut after its time, like corrupted bytes
    let error = Key::decode(&mut DecodingVec::new(b"\x02\x00\x00\x07\x08")).unwrap_err();
    assert!(matches!(error, EnumError4::V3(TupleError2::C2(_))));
    let error = Key::decode(&mut DecodingVec::new(b"\x03\xff")).unwrap_err();
    assert!(matches!(error, EnumError4::V4(_)));
}

/// Like `Key`, without the variant that reads till the end.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Arbitrary, Fiole)]
#[repr(u8)]
enum Bounded {
    Version = 0,
    User(#[fiole(codec = OrderedU32)] u32) = 1,
    Meal {
        #[fiole(codec = OrderedU32)]
        at: u32,
        #[fiole(codec = U8)]
        bowls: u8,
    } = 2,
}

#[test]
fn an_enum_is_self_delimiting_when_the_last_field_of_every_variant_is() {
    assert_self_delimiting::<Bounded>();
    let bytes = <(Bounded, U8)>::encode_alloc(&(Bounded::User(7), 3))
        .unwrap()
        .finish();
    assert_eq!(decoded::<(Bounded, U8)>(&bytes), (Bounded::User(7), 3));
}

#[test]
fn enums_with_fields_survive_a_round_trip() {
    arbtest::arbtest(check_round_trip::<Key, Key>);
}

#[test]
fn enums_with_fields_is_self_delimited() {
    arbtest::arbtest(check_self_delimiting::<Bounded, Bounded>);
}

#[test]
fn enums_with_fields_sort_like_their_variants_then_their_fields() {
    arbtest::arbtest(check_order_preserving::<Key, Key>);
}

/// A variant with named fields, read back without copying the strings.
#[derive(Debug, PartialEq, Fiole)]
#[repr(u8)]
enum Truc {
    Version = 0,
    User {
        #[fiole(codec = Terminated<Str>)]
        username: StrView,
        #[fiole(codec = Str)]
        dog: StrView,
    } = 1,
}

#[test]
fn a_variant_with_named_fields_is_written_like_the_tuple_of_its_fields() {
    let user = Truc::User {
        username: "irevoire".into(),
        dog: "kefir".into(),
    };
    assert_eq!(encoded::<Truc>(&user), b"\x01irevoire\x00kefir");
    assert_eq!(
        encoded::<Truc>(&user),
        encoded::<(Bovin<u64>, &Terminated<Str>, &Str)>(&(1, "irevoire", "kefir"))
    );
    assert_eq!(decoded::<Truc>(&encoded::<Truc>(&user)), user);
    assert_eq!(decoded::<Truc>(b"\x00"), Truc::Version);
}

/// An enum in the fields of another: `Bounded` is self-delimiting, so it can
/// be followed by another field, and `Nested` is self-delimiting as well.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Arbitrary, Fiole)]
#[repr(u8)]
enum Nested {
    Version = 0,
    Meal(#[fiole(codec = Bounded)] Bounded, #[fiole(codec = U8)] u8) = 1,
    Last(#[fiole(codec = Bounded)] Bounded) = 2,
}

/// The last field of `Bad` is `Key`, which isn't self-delimiting: `Bad`
/// is still a codec, but isn't self-delimiting either.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Arbitrary, Fiole)]
#[repr(u8)]
enum Bad {
    Version = 0,
    Key(#[fiole(codec = Bounded)] Bounded, #[fiole(codec = Key)] Key) = 1,
}

#[test]
fn an_enum_in_a_variant_is_written_with_its_own_tag() {
    let nested = Nested::Meal(Bounded::User(7), 3);
    assert_eq!(
        encoded::<Nested>(&nested),
        encoded::<(Bovin<u64>, Bounded, U8)>(&(1, Bounded::User(7), 3))
    );
    assert_eq!(encoded::<Nested>(&nested), b"\x01\x01\x00\x00\x00\x07\x03");
    assert_eq!(decoded::<Nested>(&encoded::<Nested>(&nested)), nested);

    let bad = Bad::Key(Bounded::Version, Key::Note("poops a lot".to_string()));
    assert_eq!(encoded::<Bad>(&bad), b"\x01\x00\x03poops a lot");
    assert_eq!(decoded::<Bad>(&encoded::<Bad>(&bad)), bad);
}

#[test]
fn an_enum_is_self_delimiting_only_when_the_enums_it_contains_are() {
    const {
        assert!(is_self_delimiting!(Bounded));
        assert!(is_self_delimiting!(Nested));
        assert!(!is_self_delimiting!(Key));
        assert!(!is_self_delimiting!(Bad));
    }

    arbtest::arbtest(check_self_delimiting::<Nested, Nested>);
    arbtest::arbtest(check_round_trip::<Bad, Bad>);
    arbtest::arbtest(check_order_preserving::<Nested, Nested>);
    arbtest::arbtest(check_order_preserving::<Bad, Bad>);
}

/// The error of the user, built from the errors it replaces.
#[derive(Debug, PartialEq)]
enum KeyError {
    Tag,
    UnknownTag(Box<[u8]>),
    Field,
}

impl From<Infallible> for KeyError {
    fn from(never: Infallible) -> Self {
        match never {}
    }
}

impl From<BovinDecodeError> for KeyError {
    fn from(_: BovinDecodeError) -> Self {
        KeyError::Tag
    }
}

impl From<UnknownTagError> for KeyError {
    fn from(UnknownTagError(tag): UnknownTagError) -> Self {
        KeyError::UnknownTag(tag)
    }
}

impl From<std::io::Error> for KeyError {
    fn from(_: std::io::Error) -> Self {
        KeyError::Field
    }
}

#[derive(Debug, PartialEq, Fiole)]
#[fiole(error = KeyError)]
#[repr(u8)]
enum Checked {
    Version = 0,
    User(#[fiole(codec = OrderedU32)] u32) = 1,
}

#[test]
fn the_error_of_an_enum_can_be_the_users() {
    assert_errors::<Checked, KeyError, KeyError>();
    assert_eq!(
        decoded::<Checked>(&encoded::<Checked>(&Checked::User(7))),
        Checked::User(7)
    );
    let error = Checked::decode(&mut DecodingVec::new(b"")).unwrap_err();
    assert_eq!(error, KeyError::Tag);
    let error = Checked::decode(&mut DecodingVec::new(b"\x02")).unwrap_err();
    assert_eq!(error, KeyError::UnknownTag(Box::new(*b"\x02")));
    let error = Checked::decode(&mut DecodingVec::new(b"\x01\x00")).unwrap_err();
    assert_eq!(error, KeyError::Field);
}

#[test]
fn the_unknown_tag_error_shows_its_bytes() {
    let error = UnknownTagError(Box::new(*b"kefir\0"));
    assert_eq!(error.to_string(), r#"no variant has the tag b"kefir\x00""#);
}

/// More variants than the largest `EnumErrorN`: only with the error of the user.
#[derive(Debug, Clone, Copy, PartialEq, Fiole)]
#[fiole(error = KeyError)]
enum Many {
    V0 = 0,
    V1 = 1,
    V2 = 2,
    V3 = 3,
    V4 = 4,
    V5 = 5,
    V6 = 6,
    V7 = 7,
    V8 = 8,
    V9 = 9,
    V10 = 10,
    V11 = 11,
    V12 = 12,
    V13 = 13,
    V14 = 14,
    V15 = 15,
    V16 = 16,
    V17 = 17,
    V18 = 18,
    V19 = 19,
    V20 = 20,
    V21 = 21,
    V22 = 22,
    V23 = 23,
    V24 = 24,
    V25 = 25,
    V26 = 26,
    V27 = 27,
    V28 = 28,
    V29 = 29,
    V30 = 30,
    V31 = 31,
    V32 = 32,
}

#[test]
fn an_enum_with_its_error_can_have_more_than_32_variants() {
    assert_eq!(encoded::<Many>(&Many::V32), b"\x20");
    assert_eq!(decoded::<Many>(b"\x20"), Many::V32);
    let error = Many::decode(&mut DecodingVec::new(b"\x21")).unwrap_err();
    assert_eq!(error, KeyError::UnknownTag(Box::new(*b"\x21")));
}

/// What Kefir did, tagged by name.
/// The variants are declared in the order of their names.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Arbitrary, Fiole)]
#[fiole(rename_all = "snake_case", tag = Terminated<Str>)]
enum Named {
    Ate(#[fiole(codec = OrderedU32)] u32),
    BellyShaved,
    #[fiole(rename = "drool")]
    Drooled {
        #[fiole(codec = U8)]
        puddles: u8,
    },
}

/// The same enum, with the length of each name before it.
#[derive(Debug, Clone, PartialEq, Eq, Arbitrary, Fiole)]
#[fiole(rename_all = "snake_case", tag = SizedCodec<Str>)]
enum LengthNamed {
    Ate(#[fiole(codec = OrderedU32)] u32),
    BellyShaved,
}

#[test]
fn a_variant_is_written_as_its_name() {
    assert_eq!(encoded::<Named>(&Named::Ate(3)), b"ate\0\0\0\0\x03");
    assert_eq!(encoded::<Named>(&Named::BellyShaved), b"belly_shaved\0");
    assert_eq!(
        encoded::<Named>(&Named::Drooled { puddles: 2 }),
        b"drool\0\x02"
    );
    assert_eq!(
        encoded::<LengthNamed>(&LengthNamed::BellyShaved),
        encoded::<SizedCodec<Str>>("belly_shaved")
    );
    for named in [
        Named::Ate(3),
        Named::BellyShaved,
        Named::Drooled { puddles: 2 },
    ] {
        assert_eq!(decoded::<Named>(&encoded::<Named>(&named)), named);
    }
}

#[test]
fn an_unknown_name_is_an_error_with_its_bytes() {
    let mut bytes = DecodingVec::new(b"slept\0 the rest");
    let error = Named::decode(&mut bytes).unwrap_err();
    assert!(matches!(&error, EnumError3::UnknownTag(tag) if **tag == *b"slept\0"));
}

#[test]
fn enums_tagged_by_name_survive_a_round_trip() {
    arbtest::arbtest(check_self_delimiting::<Named, Named>);
    arbtest::arbtest(check_self_delimiting::<LengthNamed, LengthNamed>);
}

#[test]
fn enums_tagged_by_terminated_names_sort_like_their_names() {
    arbtest::arbtest(check_order_preserving::<Named, Named>);
}

/// An enum tagged by name with the case `$case`.
/// It gives the name of each of its variants.
macro_rules! names {
    ($case:literal) => {{
        #[derive(Fiole)]
        #[fiole(rename_all = $case, tag = Terminated<Str>)]
        #[allow(clippy::upper_case_acronyms)]
        enum Names {
            BellyShaved,
            HTTPServer,
            UserId,
            Version2,
        }
        [
            Names::BellyShaved,
            Names::HTTPServer,
            Names::UserId,
            Names::Version2,
        ]
        .map(|name| String::from_utf8(encoded::<Names>(&name)).unwrap())
    }};
}

#[test]
fn rename_all_takes_the_cases_of_serde() {
    // convert_case gives these names. It differs from serde in two ways.
    // PascalCase rewrites acronyms, so `HTTPServer` is "HttpServer".
    // A digit starts a word, so `Version2` is "version_2" in snake_case.
    assert_eq!(
        names!("lowercase"),
        ["bellyshaved\0", "httpserver\0", "userid\0", "version2\0"]
    );
    assert_eq!(
        names!("UPPERCASE"),
        ["BELLYSHAVED\0", "HTTPSERVER\0", "USERID\0", "VERSION2\0"]
    );
    assert_eq!(
        names!("PascalCase"),
        ["BellyShaved\0", "HttpServer\0", "UserId\0", "Version2\0"]
    );
    assert_eq!(
        names!("camelCase"),
        ["bellyShaved\0", "httpServer\0", "userId\0", "version2\0"]
    );
    assert_eq!(
        names!("snake_case"),
        [
            "belly_shaved\0",
            "http_server\0",
            "user_id\0",
            "version_2\0"
        ]
    );
    assert_eq!(
        names!("SCREAMING_SNAKE_CASE"),
        [
            "BELLY_SHAVED\0",
            "HTTP_SERVER\0",
            "USER_ID\0",
            "VERSION_2\0"
        ]
    );
    assert_eq!(
        names!("kebab-case"),
        [
            "belly-shaved\0",
            "http-server\0",
            "user-id\0",
            "version-2\0"
        ]
    );
    assert_eq!(
        names!("SCREAMING-KEBAB-CASE"),
        [
            "BELLY-SHAVED\0",
            "HTTP-SERVER\0",
            "USER-ID\0",
            "VERSION-2\0"
        ]
    );
}

/// Variants called like the associated types of the codecs.
/// That's useful to make sure the derive macro doesn't refers to the
/// enum variants instead of the actual types we're looking for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Fiole)]
#[repr(u8)]
enum Outcome {
    Item = 0,
    Error = 1,
}

#[test]
fn variants_can_be_called_like_the_types_of_the_codecs() {
    assert_eq!(encoded::<Outcome>(&Outcome::Item), [0]);
    assert_eq!(encoded::<Outcome>(&Outcome::Error), [1]);
    assert_eq!(decoded::<Outcome>(&[1]), Outcome::Error);
}

/// A variant that can't be made, nor read. Its field are `!`, which is
/// equivalent to `Infallible` since Rust 1.100.
#[derive(Debug, Fiole)]
#[repr(u8)]
enum Sealed {
    Open = 0,
    Closed(#[fiole(codec = Infallible)] Infallible) = 1,
    Locked(
        #[fiole(codec = U8)] u8,
        #[fiole(codec = Infallible)] Infallible,
    ) = 2,
}

#[test]
fn a_variant_with_a_never_field_cant_be_read() {
    assert_eq!(encoded::<Sealed>(&Sealed::Open), [0]);
    assert!(matches!(decoded::<Sealed>(&[0]), Sealed::Open));
    let error = Sealed::decode(&mut DecodingVec::new(b"\x01")).unwrap_err();
    insta::assert_snapshot!(error, @"nothing can be decoded as `!`, it has no value");
    let error = Sealed::decode(&mut DecodingVec::new(b"\x02\x07")).unwrap_err();
    insta::assert_snapshot!(error, @"nothing can be decoded as `!`, it has no value");
}

/// A struct that can't be made, nor read.
#[derive(Debug, Fiole)]
struct Never {
    #[fiole(codec = U8)]
    _id: u8,
    #[fiole(codec = Infallible)]
    _never: Infallible,
}

#[test]
fn a_struct_with_a_never_field_cant_be_read() {
    let error = Never::decode(&mut DecodingVec::new(b"\x07")).unwrap_err();
    insta::assert_snapshot!(error, @"nothing can be decoded as `!`, it has no value");
}
