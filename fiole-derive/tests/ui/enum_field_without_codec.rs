use fiole::Fiole;

#[derive(Fiole)]
#[repr(u8)]
enum Key {
    Users(u32) = 0,
}

fn main() {}
