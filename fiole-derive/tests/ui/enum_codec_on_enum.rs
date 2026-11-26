use fiole::Fiole;

#[derive(Fiole)]
#[fiole(codec = fiole::codec::U8)]
enum Event {
    Drooled = 0,
}

fn main() {}
