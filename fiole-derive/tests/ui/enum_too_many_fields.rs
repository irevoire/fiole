use fiole::Fiole;

#[derive(Fiole)]
#[repr(u8)]
enum Key {
    Wide(#[fiole(codec = fiole::codec::U8)] u8, #[fiole(codec = fiole::codec::U8)] u8, #[fiole(codec = fiole::codec::U8)] u8, #[fiole(codec = fiole::codec::U8)] u8, #[fiole(codec = fiole::codec::U8)] u8, #[fiole(codec = fiole::codec::U8)] u8, #[fiole(codec = fiole::codec::U8)] u8, #[fiole(codec = fiole::codec::U8)] u8, #[fiole(codec = fiole::codec::U8)] u8, #[fiole(codec = fiole::codec::U8)] u8, #[fiole(codec = fiole::codec::U8)] u8, #[fiole(codec = fiole::codec::U8)] u8, #[fiole(codec = fiole::codec::U8)] u8, #[fiole(codec = fiole::codec::U8)] u8, #[fiole(codec = fiole::codec::U8)] u8, #[fiole(codec = fiole::codec::U8)] u8, #[fiole(codec = fiole::codec::U8)] u8, #[fiole(codec = fiole::codec::U8)] u8, #[fiole(codec = fiole::codec::U8)] u8, #[fiole(codec = fiole::codec::U8)] u8, ) = 0,
}

fn main() {}
