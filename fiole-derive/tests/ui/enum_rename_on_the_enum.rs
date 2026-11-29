use fiole::Fiole;

#[derive(Fiole)]
#[fiole(rename = "queue")]
enum Queue {
    Version = 0,
}

fn main() {}
