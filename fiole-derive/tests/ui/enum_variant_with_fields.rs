use fiole::Fiole;

#[derive(Fiole)]
#[repr(u8)]
enum Key {
    Version = 0,
    Users(#[fiole(codec = fiole::codec::OrderedU32)] u32) = 1,
}

fn main() {}
