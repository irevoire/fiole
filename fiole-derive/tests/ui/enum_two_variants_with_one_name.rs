use fiole::Fiole;

#[derive(Fiole)]
#[fiole(rename_all = "lowercase", tag = fiole::codec::Terminated<fiole::codec::Str>)]
#[allow(clippy::upper_case_acronyms)]
enum Queue {
    Foo,
    FOO,
}

#[derive(Fiole)]
#[fiole(rename_all = "snake_case", tag = fiole::codec::Terminated<fiole::codec::Str>)]
enum Other {
    FailedTasks,
    #[fiole(rename = "failed_tasks")]
    Failed,
}

fn main() {}
