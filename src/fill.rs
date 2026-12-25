/**************************************************************************************************/

/// What a tap fills shapes with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fill {
    White,
    LightGray,
    DarkGray,
    Black,
}

impl Fill {
    /// In the order of their numbers, which is that of the panel too.
    pub const ALL: [Self; 4] = [Self::White, Self::LightGray, Self::DarkGray, Self::Black];

    /// The number that the pens of the note app have for it.
    pub fn shade(self) -> u8 {
        match self {
            Self::White => 254,
            Self::LightGray => 201,
            Self::DarkGray => 157,
            Self::Black => 0,
        }
    }
}

/**************************************************************************************************/
