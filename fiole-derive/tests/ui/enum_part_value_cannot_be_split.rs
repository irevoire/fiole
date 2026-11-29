use fiole::codec::{OrderedU32, Str};
use fiole::{Fiole, Parts};

#[derive(Fiole)]
#[repr(u8)]
enum Main {
    #[fiole(value = Str)]
    Fine(#[fiole(codec = OrderedU32)] u32) = 0,
    #[fiole(value = Parts)]
    AfterACodec(#[fiole(codec = OrderedU32)] u32) = 1,
    #[fiole(value = Parts)]
    WithoutFields = 2,
    #[fiole(value = Parts)]
    NotLast {
        #[fiole(codec = Queue)]
        queue: Queue,
        #[fiole(codec = OrderedU32)]
        id: u32,
    } = 3,
    #[fiole(value = u32)]
    NotACodec = 4,
}

#[derive(Fiole)]
enum Queue {
    #[fiole(value = Str)]
    Version = 0,
}

fn main() {}
