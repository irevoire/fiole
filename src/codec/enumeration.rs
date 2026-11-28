use std::fmt;

// The errors of the codecs `#[derive(Fiole)]` makes from an enum: one type
// per number of variants, like the `TupleErrorN` of the tuples of codecs.

macro_rules! enum_error_impl {
    ($error_name:ident => [$($V:ident)+]) => {
        /// The error of the codec of an enum deriving `Fiole`: the one of
        /// its tag, or the one of the payload of a variant.
        ///
        /// `V1` is the error of the payload of the first variant, `V2` the one of
        /// the second, and so on: `Infallible` for a variant without fields, the
        /// error of its codec for one field, and the `TupleErrorN` of the errors
        /// of its fields for several.
        #[derive(Debug)]
        pub enum $error_name<T, $($V),+> {
            /// The codec of the tag failed, like when the bytes end before the tag.
            Tag(T),
            /// The bytes of a tag no variant has, like a tag written by a
            /// newer version. Only returned when decoding.
            UnknownTag(Box<[u8]>),
            $(
                #[allow(missing_docs)]
                $V($V),
            )+
        }

        paste! {
        impl<T, $($V),+> $error_name<T, $($V),+> {
            $(
                #[allow(nonstandard_style)]
                pub fn [<unwrap_ $V>](self) -> $V {
                    match self {
                        Self::$V($V) => $V,
                        _other => panic!("Unwrapped the wrong variant"),
                    }
                }
            )+
        }
        }

        impl<T: fmt::Display, $($V: fmt::Display),+> fmt::Display for $error_name<T, $($V),+> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                #[allow(nonstandard_style)]
                match self {
                    Self::Tag(error) => error.fmt(f),
                    Self::UnknownTag(tag) => fmt_unknown_tag(tag, f),
                    $(Self::$V($V) => $V.fmt(f)),+
                }
            }
        }

        impl<T: std::error::Error, $($V: std::error::Error),+> std::error::Error
            for $error_name<T, $($V),+>
        {
        }
    };
    ($N:literal) => {
        paste! {
        seq!{M in 1..=$N {
            enum_error_impl! {
                [<EnumError $N>] => [#(V~M)*]
            }
        }}
        }
    };
}

use paste::paste;
use seq_macro::seq;

seq!(N in 1..=32 {
    enum_error_impl!(N);
});

/// An unknown tag.
///
/// Typical reason you'll encounter this error are:
/// - You updated your enum in the code but the data on disk still works with
///   the previous version of the code
/// - There is a conflict between multiple keyspaces and two codecs ends up
///   generating the same kind of prefixes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownTagError(pub Box<[u8]>);

impl fmt::Display for UnknownTagError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt_unknown_tag(&self.0, f)
    }
}

fn fmt_unknown_tag(tag: &[u8], f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "no variant has the tag b\"{}\"", tag.escape_ascii())
}

impl std::error::Error for UnknownTagError {}

#[cfg(test)]
mod test {
    use std::convert::Infallible;
    use std::error::Error;

    use crate::codec::{EnumError2, EnumError32, NonEmptyError, VarUintDecodeError};

    type TwoVariants = EnumError2<VarUintDecodeError, Infallible, NonEmptyError>;

    #[test]
    fn displays_the_error_it_holds() {
        let error = TwoVariants::V2(NonEmptyError);
        assert_eq!(error.to_string(), NonEmptyError.to_string());

        let error = TwoVariants::Tag(VarUintDecodeError::Overflow);
        assert_eq!(error.to_string(), VarUintDecodeError::Overflow.to_string());
    }

    #[test]
    fn displays_the_unknown_tag() {
        let error = TwoVariants::UnknownTag(Box::new(*b"kefir\0"));
        assert_eq!(error.to_string(), r#"no variant has the tag b"kefir\x00""#);
    }

    #[test]
    #[allow(non_snake_case)]
    fn unwrap_Vn_returns_the_error_of_the_variant() {
        let _: NonEmptyError = TwoVariants::V2(NonEmptyError).unwrap_V2();
    }

    #[test]
    #[should_panic = "Unwrapped the wrong variant"]
    fn unwrapping_the_wrong_variant_panics() {
        TwoVariants::V2(NonEmptyError).unwrap_V1();
    }

    #[test]
    fn is_an_error_up_to_32_variants() {
        fn is_error<E: Error>() {}
        is_error::<TwoVariants>();
        seq_macro::seq!(N in 1..=32 {
            is_error::<EnumError32<Infallible, #(Infallible,)*>>();
        });
    }
}
