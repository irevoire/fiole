use fiole::Fiole;

#[derive(Fiole)]
#[fiole(rename_all = "snake_case", tag = fiole::codec::Terminated<fiole::codec::Str>)]
enum Queue {
    #[fiole(rename = version)]
    Version,
}

#[derive(Fiole)]
#[fiole(rename_all = "snake_case", tag = fiole::codec::Terminated<fiole::codec::Str>)]
enum Other {
    #[fiole(rename = "a", rename = "b")]
    Version,
}

fn main() {}
