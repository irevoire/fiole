use fiole::Fiole;

#[derive(Fiole)]
#[repr(u8)]
enum Key {
    Version = 0,
    User(#[fiole(codec = fiole::codec::OrderedU32)] String) = 1,
}

fn main() {}
