use fiole::Fiole;

#[derive(Fiole)]
enum Main {
    #[fiole(value = fiole::codec::Str, value = fiole::codec::Str)]
    Users = 0,
}

fn main() {}
