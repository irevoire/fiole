use fiole::Fiole;

#[derive(Fiole)]
#[fiole(rename_all = "snake_case")]
enum Queue {
    Version,
}

fn main() {}
