use fiole::Fiole;

#[derive(Fiole)]
enum Queue {
    #[fiole(rename = "version")]
    Version = 0,
}

fn main() {}
