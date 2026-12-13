use fiole::Fiole;

#[derive(Fiole)]
#[fiole(tag = fiole::codec::Bovin<u64>)]
#[fiole(tag = fiole::codec::U8)]
enum Event {
    Drooled = 0,
}

fn main() {}
