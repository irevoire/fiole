use fiole::Fiole;

#[derive(Fiole)]
#[allow(clippy::upper_case_acronyms)]
enum Main {
    #[fiole(value = fiole::codec::Str)]
    HTTP = 0,
}

fn main() {}
