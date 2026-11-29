use fiole::Fiole;

#[derive(Fiole)]
#[fiole(rename_all = "snake_case", tag = fiole::codec::U8)]
enum Queue {
    Version,
    #[fiole(rename = "failed_tasks")]
    Failed,
}

#[derive(Fiole)]
#[fiole(rename_all = "snake_case", tag = fiole::codec::U8)]
enum Parts {
    #[fiole(value = fiole::codec::Str)]
    Version,
}

fn main() {}
