use fiole::Fiole;

#[derive(Fiole)]
enum Event {
    Drooled = 0,
    // You must specify the tag of _every_ variant
    Pooped,
}

fn main() {}
