use supernote_ink::{HEIGHT, WIDTH};

use crate::Point;

/**************************************************************************************************/

/// By how many quarters the screen is turned. The panel itself is built in as if turned by one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rotation(u32);

impl Rotation {
    pub const fn new(quarters: u32) -> Self { Self(quarters % 4) }

    pub fn quarters(self) -> u32 { self.0 }

    /// The width and height of the screen as turned.
    pub fn size(self) -> (u32, u32) {
        let (long, short) = (WIDTH as u32, HEIGHT as u32);

        if self.0.is_multiple_of(2) {
            (short, long)
        } else {
            (long, short)
        }
    }

    /// Where a pixel of the screen is on the panel.
    pub fn to_panel(self, x: i32, y: i32) -> (i32, i32) {
        match self.0 {
            0 => (y, HEIGHT - 1 - x),
            1 => (x, y),
            2 => (WIDTH - 1 - y, x),
            _ => (WIDTH - 1 - x, HEIGHT - 1 - y),
        }
    }

    /// Where a pixel of the panel is on the screen.
    pub fn to_screen(self, x: i32, y: i32) -> Point {
        let (x, y) = match self.0 {
            0 => (HEIGHT - 1 - y, x),
            1 => (x, y),
            2 => (y, WIDTH - 1 - x),
            _ => (WIDTH - 1 - x, HEIGHT - 1 - y),
        };

        Point { x: x.into(), y: y.into() }
    }

    /// Where a touch is on the screen: the host reports them as if the screen was upright.
    pub fn turn_upright(self, x: i32, y: i32) -> Point {
        let (x, y) = Self(0).to_panel(x, y);
        self.to_screen(x, y)
    }
}

/**************************************************************************************************/

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turns_there_and_back() {
        for rotation in (0..4).map(Rotation::new) {
            let (width, height) = rotation.size();

            for (x, y) in [(0, 0), (width as i32 - 1, 7), (300, height as i32 - 1)] {
                let (across, down) = rotation.to_panel(x, y);
                assert!((0..WIDTH).contains(&across) && (0..HEIGHT).contains(&down));
                let back = rotation.to_screen(across, down);
                assert_eq!((back.x as i32, back.y as i32), (x, y));
            }
        }
    }

    #[test]
    fn turns_touches_with_the_screen() {
        let button = |quarters, x, y| {
            let at = Rotation::new(quarters).turn_upright(x, y);
            (at.x, at.y)
        };

        assert_eq!(button(0, 48, 1252), (48.0, 1252.0));
        assert_eq!(button(1, 152, 48), (48.0, 1251.0));
        assert_eq!(button(2, 1355, 619), (48.0, 1252.0));
        assert_eq!(button(3, 1252, 1823), (48.0, 1252.0));
    }
}

/**************************************************************************************************/
