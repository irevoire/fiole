use std::convert::Infallible;

use fiole::Fiole;
use fiole::codec::{Text, UnknownTagError, VarUintDecodeError};

#[derive(Debug)]
enum KeyError {}

impl From<Infallible> for KeyError {
    fn from(never: Infallible) -> Self {
        match never {}
    }
}

impl From<VarUintDecodeError> for KeyError {
    fn from(_: VarUintDecodeError) -> Self {
        unimplemented!()
    }
}

impl From<UnknownTagError> for KeyError {
    fn from(_: UnknownTagError) -> Self {
        unimplemented!()
    }
}

// `KeyError` can't be built from the error of `Text<u32>`
#[derive(Fiole)]
#[fiole(error = KeyError)]
#[repr(u8)]
enum Key {
    Version = 0,
    User(#[fiole(codec = Text<u32>)] u32) = 1,
}

fn main() {}
