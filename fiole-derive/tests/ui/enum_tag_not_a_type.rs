use fiole::Fiole;

#[derive(Fiole)]
#[fiole(tag = 8)]
enum Event {
    Drooled = 0,
}

fn main() {}
