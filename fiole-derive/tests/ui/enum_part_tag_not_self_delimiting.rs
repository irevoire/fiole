use fiole::Fiole;

#[derive(Fiole)]
#[fiole(tag = fiole::codec::Text<u32>)]
enum Main {
    #[fiole(value = fiole::codec::Str)]
    Users = 0,
}

fn main() {}
