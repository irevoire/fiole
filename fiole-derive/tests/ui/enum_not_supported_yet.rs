use fiole::Fiole;

// Everything it says is valid, but the derive doesn't generate the codec of an enum yet
#[derive(Fiole)]
#[repr(u8)]
enum Key {
    Version = 0,
    Users(#[fiole(codec = fiole::codec::OrderedU32)] u32) = 1,
}

fn main() {}
