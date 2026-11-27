use fiole::Fiole;

// `Text<u32>` reads till the end, so `U8` cannot follow
#[derive(Fiole)]
#[repr(u8)]
enum Key {
    Version = 0,
    Meal(
        #[fiole(codec = fiole::codec::Text<u32>)] u32,
        #[fiole(codec = fiole::codec::U8)] u8,
    ) = 1,
}

fn main() {}
