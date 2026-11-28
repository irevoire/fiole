use fiole::Fiole;

#[derive(Fiole)]
enum Main {
    #[fiole(value = 1)]
    Users = 0,
}

#[derive(Fiole)]
enum Other {
    #[fiole(value)]
    Users = 0,
}

fn main() {}
