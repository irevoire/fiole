use fiole::Fiole;

#[derive(Fiole)]
#[fiole(tag = u32)]
enum Event {
    Pooped = 0,
}

fn main() {}
