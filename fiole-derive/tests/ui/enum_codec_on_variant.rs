use fiole::Fiole;

#[derive(Fiole)]
#[repr(u8)]
enum Key {
    // The codec goes on the field
    #[fiole(codec = fiole::codec::OrderedU32)]
    Users(u32) = 0,
}

fn main() {}
