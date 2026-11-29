use fiole::Fiole;

#[derive(Fiole)]
#[fiole(rename_all = "Title Case", tag = fiole::codec::Terminated<fiole::codec::Str>)]
enum Queue {
    Version,
}

#[derive(Fiole)]
#[fiole(rename_all = snake_case, tag = fiole::codec::Terminated<fiole::codec::Str>)]
enum Other {
    Version,
}

fn main() {}
