use fiole::Fiole;

// `U8` writes a `u8`: 300 doesn't fit in it
#[derive(Fiole)]
#[fiole(tag = fiole::codec::U8)]
enum Event {
    Pooped = 0,
    Ate = 300,
}

fn main() {}
