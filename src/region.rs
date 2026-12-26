//! Whether something was drawn all around a point. The note app fills the whole page otherwise.

use std::{collections::VecDeque, io::Result};

use supernote_ink::{HEIGHT, Layer, Rect, WIDTH};

use crate::{Point, Template, View};

/**************************************************************************************************/

/// Pixels are looked at in blocks of that many, across and down.
const BLOCK: usize = 4;

/// How many blocks to add around lines, to close the gaps of dashed ones. Real gaps of up to some
/// 16 pixels count as closed too.
const REACH: i32 = 2;

/// How many blocks away from lines there has to be space, or the shape is too small to look at.
const SEARCH: usize = 4;

/// The most difference between shades that are the same.
const TOLERANCE: u8 = 1;

/// How the display stores white.
const WHITE: u8 = 15;

/**************************************************************************************************/

/// Looks at what the display shows at a point of the screen.
pub fn is_closed(at: Point, template: Template, view: View) -> Result<bool> {
    let Some(panel) = Rect::new(0, 0, WIDTH - 1, HEIGHT - 1) else { return Ok(true) };
    let page = Layer::open()?.page(panel);
    let rotation = view.rotation;
    let (width, height) = rotation.size();
    let size = (width as i32, height as i32);
    let has_line = |x, y| view.has_line(template, x, y);

    let inside = shade_at(at, has_line, |x, y| {
        let (x, y) = rotation.to_panel(x, y);
        panel.index(x, y).map_or(WHITE, |at| page[at] & 0xf)
    });

    let mut walls = Walls::new(inside, size, has_line);

    for (row, y) in page.as_chunks::<{ WIDTH as usize }>().0.iter().zip(0..) {
        for (&shade, x) in row.iter().zip(0..) {
            if walls.is_other(shade & 0xf) {
                let Point { x, y } = rotation.to_screen(x, y);
                walls.add(x as i32, y as i32);
            }
        }
    }

    Ok(is_enclosed(at, &walls.blocks))
}

/**************************************************************************************************/

/// Blocks of the page, with some of them marked.
#[derive(Clone)]
struct Blocks {
    width: i32,
    height: i32,
    is_marked: Vec<bool>,
}

impl Blocks {
    fn new((width, height): (i32, i32)) -> Self {
        let blocks = |pixels: i32| (pixels as usize).div_ceil(BLOCK) as i32;
        let (width, height) = (blocks(width), blocks(height));
        let is_marked = vec![false; (width * height) as usize];
        Self { width, height, is_marked }
    }

    fn index(&self, (x, y): (i32, i32)) -> Option<usize> {
        let is_inside = (0..self.width).contains(&x) && (0..self.height).contains(&y);
        is_inside.then_some((y * self.width + x) as usize)
    }

    /// Whether it is on the page and marked.
    fn has(&self, block: (i32, i32)) -> bool {
        self.index(block).is_some_and(|at| self.is_marked[at])
    }

    /// Returns whether that is new.
    fn mark(&mut self, block: (i32, i32)) -> bool {
        self.index(block)
            .is_some_and(|at| !std::mem::replace(&mut self.is_marked[at], true))
    }

    /// With all blocks marked that are close to a marked one.
    fn grown(&self) -> Self {
        let grow = |blocks: &Self, (dx, dy): (i32, i32)| {
            let mut grown = blocks.clone();

            for (x, y) in blocks.all().filter(|&block| blocks.has(block)) {
                for by in -REACH..=REACH {
                    grown.mark((x + dx * by, y + dy * by));
                }
            }

            grown
        };

        grow(&grow(self, (1, 0)), (0, 1))
    }

    fn all(&self) -> impl Iterator<Item = (i32, i32)> + use<> {
        let width = self.width;
        (0..self.height).flat_map(move |y| (0..width).map(move |x| (x, y)))
    }
}

/**************************************************************************************************/

/// Collects what has another shade than the inside of a shape.
struct Walls<F> {
    blocks: Blocks,
    inside: u8,

    /// Where the template has lines.
    has_line: F,
}

impl<F: Fn(i32, i32) -> bool> Walls<F> {
    fn new(inside: u8, size: (i32, i32), has_line: F) -> Self {
        Self {
            blocks: Blocks::new(size),
            inside,
            has_line,
        }
    }

    fn is_other(&self, shade: u8) -> bool { shade.abs_diff(self.inside) > TOLERANCE }

    /// Takes a pixel for which `is_other` is true. Most are in blocks that have one already, which
    /// is faster to tell than where the template has lines.
    fn add(&mut self, x: i32, y: i32) {
        let block = block(x, y);

        if !self.blocks.has(block) && !(self.has_line)(x, y) {
            self.blocks.mark(block);
        }
    }
}

/**************************************************************************************************/

fn block(x: i32, y: i32) -> (i32, i32) { (x / BLOCK as i32, y / BLOCK as i32) }

/// The shade around a point without the lines of the template, of 4 bits.
fn shade_at(at: Point, has_line: impl Fn(i32, i32) -> bool, shade: impl Fn(i32, i32) -> u8) -> u8 {
    let (x, y) = (at.x as i32, at.y as i32);

    let mut shades: Vec<_> = (-2..=2)
        .flat_map(|dx| (-2..=2).map(move |dy| (x + dx, y + dy)))
        .filter(|&(x, y)| !has_line(x, y))
        .map(|(x, y)| shade(x, y))
        .collect();

    shades.sort_unstable();
    shades.get(shades.len() / 2).copied().unwrap_or(WHITE)
}

fn is_enclosed(at: Point, walls: &Blocks) -> bool {
    let closed = walls.grown();
    let start = block(at.x as i32, at.y as i32);

    // Close to a line, the space on the same side of it counts.
    let Some(start) = spread(start, walls, SEARCH).find(|&block| !closed.has(block)) else {
        return true;
    };

    spread(start, &closed, usize::MAX)
        .all(|(x, y)| x > 0 && y > 0 && x < closed.width - 1 && y < closed.height - 1)
}

/// All blocks that can be reached without crossing walls in that many steps, the closest first.
fn spread(
    start: (i32, i32),
    walls: &Blocks,
    steps: usize,
) -> impl Iterator<Item = (i32, i32)> + use<'_> {
    let mut seen = Blocks {
        is_marked: vec![false; walls.is_marked.len()],
        ..*walls
    };

    seen.mark(start);
    let mut next = VecDeque::from([(start, 0)]);

    std::iter::from_fn(move || {
        let ((x, y), step) = next.pop_front()?;

        if step < steps {
            for block in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
                if !walls.has(block) && seen.mark(block) {
                    next.push_back((block, step + 1));
                }
            }
        }

        Some((x, y))
    })
}

/**************************************************************************************************/

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::{Line, Style, bars};

    const SIZE: (i32, i32) = (624, 504);

    fn point((x, y): (i32, i32)) -> Point { Point { x: x.into(), y: y.into() } }

    /// The sides of a shape on the isometric template.
    fn sides() -> Vec<Line> {
        let corners = [(104, 252), (260, 162), (416, 252), (260, 342)].map(point);
        (0..4).map(|i| [corners[i], corners[(i + 1) % 4]]).collect()
    }

    /// Whether a point is enclosed on a page of the template with these lines.
    fn is_enclosed(at: (i32, i32), lines: &[Line], style: Style, thickness: f64) -> bool {
        let template = Template::Isometric;
        let bars = lines.iter().flat_map(|&line| bars(line, style, thickness, template));

        let ink: HashSet<_> = if style == Style::Solid {
            lines.iter().flat_map(|&line| pixels(line, thickness / 100.0)).collect()
        } else {
            bars.flat_map(|(line, thickness)| pixels(line, thickness)).collect()
        };

        is_enclosed_by(at, template, |x, y| {
            if ink.contains(&(x, y)) || template.has_line(x, y, SIZE) {
                0
            } else {
                WHITE
            }
        })
    }

    /// The same for a page with these shades.
    fn is_enclosed_by(at: (i32, i32), template: Template, shade: impl Fn(i32, i32) -> u8) -> bool {
        let at = point(at);
        let has_line = |x, y| template.has_line(x, y, SIZE);
        let mut walls = Walls::new(shade_at(at, has_line, &shade), SIZE, has_line);

        for (x, y) in (0..SIZE.1).flat_map(|y| (0..SIZE.0).map(move |x| (x, y))) {
            if walls.is_other(shade(x, y)) {
                walls.add(x, y);
            }
        }

        super::is_enclosed(at, &walls.blocks)
    }

    fn pixels([a, b]: Line, thickness: f64) -> Vec<(i32, i32)> {
        let steps = (b.x - a.x).hypot(b.y - a.y) as i32 * 2;
        let half = (thickness / 2.0) as i32;

        (0..=steps)
            .map(|i| f64::from(i) / f64::from(steps.max(1)))
            .map(|part| (a.x + (b.x - a.x) * part, a.y + (b.y - a.y) * part))
            .flat_map(|(x, y)| {
                (-half..=half).flat_map(move |dx| {
                    (-half..=half).map(move |dy| (x as i32 + dx, y as i32 + dy))
                })
            })
            .collect()
    }

    #[test]
    fn tells_inside_from_outside() {
        for style in Style::ALL {
            for thickness in [300.0, 1000.0, 1600.0] {
                let is_enclosed = |at| is_enclosed(at, &sides(), style, thickness);
                assert!(is_enclosed((260, 252)), "{style:?} {thickness}");
                assert!(is_enclosed((266, 270)));
                assert!(!is_enclosed((40, 60)), "{style:?} {thickness}");
                assert!(!is_enclosed((260, 380)));
            }
        }
    }

    #[test]
    fn needs_all_sides() {
        for missing in 0..4 {
            let mut lines = sides();
            lines.remove(missing);
            assert!(!is_enclosed((260, 252), &lines, Style::Solid, 300.0));
        }

        assert!(!is_enclosed((260, 252), &[], Style::Solid, 300.0));
    }

    #[test]
    fn close_to_a_line_its_side_counts() {
        // The side at the top left passes through (182, 207).
        assert!(is_enclosed((182, 214), &sides(), Style::Solid, 300.0));
        assert!(!is_enclosed((182, 200), &sides(), Style::Solid, 300.0));
    }

    #[test]
    fn sees_shapes_that_are_filled() {
        let is_inside = |x: i32, y: i32| (x - 260).abs() * 90 + (y - 252).abs() * 156 < 156 * 90;

        for filled in [0, 9, 12] {
            let shade = |x, y| if is_inside(x, y) { filled } else { WHITE };
            assert!(is_enclosed_by((260, 252), Template::Square, shade));
            assert!(!is_enclosed_by((60, 60), Template::Square, shade));
        }
    }
}

/**************************************************************************************************/
