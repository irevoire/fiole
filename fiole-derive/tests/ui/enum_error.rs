use fiole::Fiole;

#[derive(Fiole)]
#[fiole(error = std::io::Error)]
enum Event {
    Pooped = 0,
}

fn main() {}
