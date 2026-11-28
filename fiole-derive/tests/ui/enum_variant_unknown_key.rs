use fiole::Fiole;

#[derive(Fiole)]
enum Event {
    #[fiole(parts)]
    Drooled = 0,
}

fn main() {}
