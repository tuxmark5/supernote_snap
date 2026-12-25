use crate::Style;

/**************************************************************************************************/

/// Where `to_bits` has the settings, and how many bits they take.
const DIVISIONS: (u32, u32) = (0, 4);
const FREE: (u32, u32) = (4, 1);
const TAPPING: (u32, u32) = (5, 1);
const STYLE: (u32, u32) = (6, 4);

/**************************************************************************************************/

/// What the user can choose. Off by default.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Settings {
    /// Into how many parts to divide the cells of the grid; 0 leaves strokes alone.
    pub divisions: u32,

    /// Whether lines may go in any direction.
    pub is_free: bool,

    /// Whether taps on two points make a line, too.
    pub is_tapping: bool,

    pub style: Style,
}

impl Settings {
    /// Undoes `to_bits`.
    pub fn from_bits(bits: u32) -> Self {
        let get = |(at, size): (u32, u32)| bits >> at & ((1 << size) - 1);

        Self {
            divisions: get(DIVISIONS),
            is_free: get(FREE) != 0,
            is_tapping: get(TAPPING) != 0,
            style: Style::ALL.get(get(STYLE) as usize).copied().unwrap_or_default(),
        }
    }

    /// A single number, for Java to pass around without knowing what there is to set.
    pub fn to_bits(self) -> u32 {
        self.divisions << DIVISIONS.0
            | u32::from(self.is_free) << FREE.0
            | u32::from(self.is_tapping) << TAPPING.0
            | (self.style as u32) << STYLE.0
    }

    /// Whether strokes become lines.
    pub fn is_on(self) -> bool { self.divisions > 0 }
}

/**************************************************************************************************/

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn survives_as_a_number() {
        for divisions in 0..3 {
            for (is_free, is_tapping) in
                [(false, false), (false, true), (true, false), (true, true)]
            {
                for style in Style::ALL {
                    let settings = Settings { divisions, is_free, is_tapping, style };
                    assert_eq!(Settings::from_bits(settings.to_bits()), settings);
                }
            }
        }

        assert_eq!(Settings::from_bits(0), Settings::default());
        assert!(!Settings::default().is_on());
    }
}

/**************************************************************************************************/
