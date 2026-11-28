use fiole::Fiole;

#[derive(Fiole)]
#[fiole(tag = fiole::codec::U8)]
enum Main {
    #[fiole(value = fiole::codec::Str)]
    Users = 300,
}

fn main() {}
