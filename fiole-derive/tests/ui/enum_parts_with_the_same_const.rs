use fiole::Fiole;

#[derive(Fiole)]
#[allow(non_camel_case_types)]
enum Main {
    #[fiole(value = fiole::codec::Str)]
    FooBar = 0,
    #[fiole(value = fiole::codec::Str)]
    Foo_Bar = 1,
}

fn main() {}
