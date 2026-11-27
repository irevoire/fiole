use fiole::Fiole;
use fiole::codec::{Encode, Text, U8};

// The last field of `Note` reads till the end: `Key` is a codec, but it
// can't be followed by anything
#[derive(Fiole)]
#[repr(u8)]
enum Key {
    Version = 0,
    Note(#[fiole(codec = Text<String>)] String) = 1,
}

fn main() {
    <(Key, U8)>::encode_alloc(&(Key::Version, 7)).unwrap();
}
