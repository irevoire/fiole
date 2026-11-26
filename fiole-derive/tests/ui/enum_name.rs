use fiole::Fiole;

#[derive(Fiole)]
#[fiole(name = EventCodec)]
enum Event {
    Drooled = 0,
}

fn main() {}
