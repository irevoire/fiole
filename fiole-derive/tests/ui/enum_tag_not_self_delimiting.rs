use fiole::Fiole;

// The fields of a variant follow its tag, so the tag must know where it ends
#[derive(Fiole)]
#[fiole(tag = fiole::codec::Text<u32>)]
enum Event {
    Pooped = 0,
}

fn main() {}
