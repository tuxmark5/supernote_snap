use crate::{Line, Point, Rotation, Template};

/**************************************************************************************************/

/// How much larger the note app shows pages that are not turned like the screen: as tall as an
/// upright screen, or as wide as one on its side.
const ZOOM: f64 = 4.0 / 3.0;

/// How far around a pixel of the screen the page still shows, in pixels of the page, as enlarging
/// it blurs its lines.
const BLUR: f64 = 0.5;

/// Where `to_bits` has the parts.
const TURNED: u32 = 2;
const X: u32 = 3;
const Y: u32 = 16;

/// The bits of each offset.
const OFFSET_BITS: u32 = 13;

/**************************************************************************************************/

/// Which part of a page the screen shows. Pages that are turned like the screen fill it; others are
/// larger, and the user moves them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub rotation: Rotation,

    /// Whether the page is on its side while the screen is upright, or the other way round.
    is_turned: bool,

    /// How far the page was moved to the left and up, in pixels of the screen.
    offset: (u32, u32),
}

impl View {
    /// Undoes `to_bits`.
    pub fn from_bits(bits: u32) -> Self {
        let get = |at: u32, size: u32| bits >> at & ((1 << size) - 1);

        Self {
            rotation: Rotation::new(get(0, TURNED)),
            is_turned: get(TURNED, 1) != 0,
            offset: (get(X, OFFSET_BITS), get(Y, OFFSET_BITS)),
        }
    }

    /// Takes what the note app says about it: 1000 or 2000, the latter for turned pages, plus the
    /// angle of the screen in degrees. That may still be about the screen as it was before.
    pub fn new(rotation: Rotation, mode: u32, (x, y): (u32, u32)) -> Self {
        let is_turned = mode >= 2000 && Rotation::new(mode % 1000 / 90) == rotation;
        let offset = if is_turned { (x, y) } else { (0, 0) };
        Self { rotation, is_turned, offset }
    }

    /// The view of a page that fills the screen.
    pub const fn whole(rotation: Rotation) -> Self {
        Self {
            rotation,
            is_turned: false,
            offset: (0, 0),
        }
    }

    /// Whether a line or dot of the template shows at a pixel of the screen.
    pub fn has_line(self, template: Template, x: i32, y: i32) -> bool {
        let (width, height) = self.page_size();
        let size = (width as i32, height as i32);

        if !self.is_turned {
            return template.has_line(x, y, size);
        }

        let span = |at: i32, offset: u32| {
            let from = f64::from(at + offset as i32) / ZOOM;
            (from - BLUR).floor() as i32..(from + 1.0 / ZOOM + BLUR).ceil() as i32
        };

        span(y, self.offset.1)
            .any(|y| span(x, self.offset.0).any(|x| template.has_line(x, y, size)))
    }

    /// The width and height of the page, in its own pixels.
    pub fn page_size(self) -> (u32, u32) {
        let (width, height) = self.rotation.size();
        if self.is_turned {
            (height, width)
        } else {
            (width, height)
        }
    }

    /// How many pixels of the screen make one of the page.
    pub fn scale(self) -> f64 { if self.is_turned { ZOOM } else { 1.0 } }

    /// A single number, for Java to pass around.
    pub fn to_bits(self) -> u32 {
        let limit = (1 << OFFSET_BITS) - 1;

        self.rotation.quarters()
            | u32::from(self.is_turned) << TURNED
            | self.offset.0.min(limit) << X
            | self.offset.1.min(limit) << Y
    }

    /// Where a point of the screen is on all of the page as shown, however large that is.
    pub fn to_canvas(self, p: Point) -> Point {
        Point {
            x: p.x + f64::from(self.offset.0),
            y: p.y + f64::from(self.offset.1),
        }
    }

    /// Where a point of the screen is on the page.
    pub fn to_page(self, p: Point) -> Point {
        let Point { x, y } = self.to_canvas(p);
        Point { x: x / self.scale(), y: y / self.scale() }
    }

    /// Where a point of the page is on the screen.
    pub fn to_screen(self, p: Point) -> Point {
        Point {
            x: p.x * self.scale() - f64::from(self.offset.0),
            y: p.y * self.scale() - f64::from(self.offset.1),
        }
    }

    pub fn line_to_screen(self, line: Line) -> Line { line.map(|p| self.to_screen(p)) }
}

/**************************************************************************************************/

#[cfg(test)]
mod tests {
    use super::*;

    fn view(quarters: u32, mode: u32, offset: (u32, u32)) -> View {
        View::new(Rotation::new(quarters), mode, offset)
    }

    #[test]
    fn survives_as_a_number() {
        for (quarters, mode, offset) in [
            (0, 1000, (0, 0)),
            (3, 1270, (0, 0)),
            (0, 2000, (1092, 0)),
            (2, 2180, (17, 0)),
            (3, 2270, (0, 1092)),
        ] {
            let view = view(quarters, mode, offset);
            assert_eq!(View::from_bits(view.to_bits()), view);
            assert!(view.to_bits() <= i32::MAX as u32);
        }
    }

    #[test]
    fn enlarges_turned_pages() {
        let page = view(0, 2000, (300, 0));
        assert_eq!(page.page_size(), (1872, 1404));
        assert_eq!(
            page.to_page(Point { x: 100.0, y: 1872.0 }),
            Point { x: 300.0, y: 1404.0 }
        );
        assert_eq!(
            page.to_screen(Point { x: 300.0, y: 1404.0 }),
            Point { x: 100.0, y: 1872.0 }
        );
        assert_eq!(view(3, 2270, (0, 0)).page_size(), (1404, 1872));
    }

    #[test]
    fn others_fill_the_screen() {
        // The last one is from before the screen was turned.
        for page in [
            view(0, 1000, (0, 0)),
            view(3, 1270, (0, 0)),
            view(3, 2000, (300, 0)),
        ] {
            let p = Point { x: 100.0, y: 200.0 };
            assert_eq!((page.to_page(p), page.to_screen(p)), (p, p));
            assert_eq!(page.page_size(), page.rotation.size());
        }
    }

    #[test]
    fn finds_the_template() {
        let page = view(0, 2000, (300, 0));
        // Columns of the grid are at 50 + 59 n on the page, and rows at 53 + 59 n.
        let line = page.to_screen(Point { x: 345.5, y: 82.5 });
        assert!(page.has_line(Template::Square, line.x as i32, line.y as i32));
        assert!(!page.has_line(Template::Square, line.x as i32 + 20, line.y as i32));
        assert!(!page.has_line(Template::Square, line.x as i32 - 20, line.y as i32));
    }
}

/**************************************************************************************************/
