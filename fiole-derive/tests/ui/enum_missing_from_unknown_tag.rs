use std::convert::Infallible;

use fiole::Fiole;
use fiole::codec::BovinDecodeError;

#[derive(Debug)]
enum KeyError {}

impl From<Infallible> for KeyError {
    fn from(never: Infallible) -> Self {
        match never {}
    }
}

impl From<BovinDecodeError> for KeyError {
    fn from(_: BovinDecodeError) -> Self {
        unimplemented!()
    }
}

// `KeyError` can't be built from an unknown tag
#[derive(Fiole)]
#[fiole(error = KeyError)]
enum Event {
    Pooped = 0,
}

fn main() {}
