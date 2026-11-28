use fiole::Fiole;

#[derive(Fiole)]
enum Main {
    #[fiole(value = fiole::codec::Str)]
    Users = 0,
    Meals = 1,
}

#[derive(Fiole)]
enum Other {
    Users = 0,
    #[fiole(value = fiole::codec::Str)]
    Meals = 1,
}

fn main() {}
