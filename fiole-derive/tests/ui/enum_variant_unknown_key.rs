use fiole::Fiole;

#[derive(Fiole)]
enum Event {
    #[fiole(default)]
    Drooled = 0,
}

fn main() {}
