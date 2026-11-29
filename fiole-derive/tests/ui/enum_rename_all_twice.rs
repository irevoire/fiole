use fiole::Fiole;

#[derive(Fiole)]
#[fiole(rename_all = "snake_case", rename_all = "camelCase")]
enum Queue {
    Version,
}

fn main() {}
