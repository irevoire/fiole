use fiole::Fiole;

#[derive(Fiole)]
// The size of the tags is the one of its codec
#[fiole(repr = u8)]
enum Event {
    Drooled = 0,
}

fn main() {}
