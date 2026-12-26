//! Which pixels to fill.

use crate::{Line, Point, Style, Template, UNITS_PER_PIXEL, View, bars};

/**************************************************************************************************/

/// The least size of the dot at a point that was tapped, and by how much it is wider than a line;
/// in pixels.
const DOT_RADIUS: f64 = 7.0;
const DOT_MARGIN: f64 = 3.0;

/**************************************************************************************************/

/// The pixels of the screen for the dot at a point of the page that was tapped.
pub fn dot(at: Point, thickness: f64, view: View) -> Vec<(i32, i32)> {
    let radius = DOT_RADIUS.max(thickness / UNITS_PER_PIXEL / 2.0 + DOT_MARGIN) * view.scale();
    let at = view.to_screen(at);
    // Needs some direction.
    fill([at, Point { x: at.x + 1e-3, ..at }], radius, true).collect()
}

/// The pixels of the screen for a line of the page, as the note app draws it.
pub fn line(
    line: Line,
    style: Style,
    thickness: f64,
    template: Template,
    view: View,
) -> Vec<(i32, i32)> {
    let bars = bars(line, style, thickness, template);
    let is_solid = bars.is_empty();

    let bars = if is_solid {
        vec![(line, (thickness / UNITS_PER_PIXEL).max(1.0))]
    } else {
        bars
    };

    bars.into_iter()
        .flat_map(move |(line, thickness)| {
            fill(
                view.line_to_screen(line),
                thickness * view.scale() / 2.0,
                is_solid,
            )
        })
        .collect()
}

/**************************************************************************************************/

/// The pixels within some distance of a line, with round ends or straight ones.
fn fill([a, b]: Line, radius: f64, is_round: bool) -> impl Iterator<Item = (i32, i32)> + use<> {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let length = dx.hypot(dy).max(f64::MIN_POSITIVE);
    let (left, right) = (a.x.min(b.x) - radius, a.x.max(b.x) + radius);
    let rows = (a.y.min(b.y) - radius).floor() as i32..(a.y.max(b.y) + radius).ceil() as i32;

    rows.flat_map(move |row| {
        let y = f64::from(row) + 0.5 - a.y;

        // Long lines would take too long otherwise.
        let (from, to) = if dy == 0.0 {
            (left, right)
        } else {
            let (middle, reach) = (a.x + y * dx / dy, radius * length / dy.abs());
            (left.max(middle - reach), right.min(middle + reach))
        };

        (from.floor() as i32..to.ceil() as i32).filter_map(move |column| {
            let x = f64::from(column) + 0.5 - a.x;
            let (along, across) = ((x * dx + y * dy) / length, (y * dx - x * dy) / length);
            let beyond = along - along.clamp(0.0, length);
            let is_inside = beyond.hypot(across) <= radius && (is_round || beyond == 0.0);
            is_inside.then_some((column, row))
        })
    })
}

/**************************************************************************************************/

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::Rotation;

    const VIEW: View = View::whole(Rotation::new(3));

    #[test]
    fn solid_lines_are_as_thick_as_the_pen() {
        let line = [Point { x: 109.0, y: 112.0 }, Point { x: 168.0, y: 112.0 }];
        let pixels = super::line(line, Style::Solid, 400.0, Template::Square, VIEW);
        let rows: HashSet<_> = pixels.iter().map(|p| p.1).collect();
        assert_eq!(rows, HashSet::from([110, 111, 112, 113]));
        assert!(pixels.contains(&(107, 111)) && !pixels.contains(&(107, 110)));
        assert_eq!(pixels.iter().map(|p| p.0).max(), Some(169));
    }

    #[test]
    fn fills_lines_of_any_direction() {
        let a = Point { x: 109.0, y: 230.0 };

        for (x, y) in [
            (109.0, 112.0),
            (286.0, 230.0),
            (286.0, 53.0),
            (168.0, 820.0),
            (40.0, 171.0),
        ] {
            let b = Point { x, y };
            let (dx, dy) = (b.x - a.x, b.y - a.y);

            let expected: HashSet<_> = (0..400)
                .flat_map(|x| (0..900).map(move |y| (x, y)))
                .filter(|&(x, y)| {
                    let (x, y) = (f64::from(x) + 0.5 - a.x, f64::from(y) + 0.5 - a.y);
                    let along = ((x * dx + y * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
                    (x - along * dx).hypot(y - along * dy) <= 2.0
                })
                .collect();

            let pixels = line([a, b], Style::Solid, 400.0, Template::Square, VIEW);
            assert_eq!(pixels.len(), expected.len());
            assert_eq!(HashSet::from_iter(pixels), expected);
        }
    }

    #[test]
    fn grows_with_the_page() {
        let view = View::new(Rotation::new(0), 2000, (120, 0));
        let line = [Point { x: 109.0, y: 112.5 }, Point { x: 168.0, y: 112.5 }];

        for style in Style::ALL {
            let pixels = super::line(line, style, 300.0, Template::Square, view);
            // Lines on the page from 107.5 to 169.5, at the very most.
            assert!(
                pixels.iter().all(|p| (23..=106).contains(&p.0)),
                "{style:?}"
            );
            assert!(pixels.iter().any(|p| p.0 < 28) && pixels.iter().any(|p| p.0 > 100));
        }

        let pixels = super::line(line, Style::Solid, 300.0, Template::Square, view);
        let rows: HashSet<_> = pixels.iter().map(|p| p.1).collect();
        assert_eq!(rows, HashSet::from([148, 149, 150, 151]));
    }

    #[test]
    fn dashes_have_gaps() {
        let line = [Point { x: 109.0, y: 112.0 }, Point { x: 109.0, y: 230.0 }];
        let pixels = super::line(line, Style::Dashed, 400.0, Template::Square, VIEW);
        let rows: HashSet<_> = pixels.iter().map(|p| p.1).collect();
        assert!(rows.contains(&112) && rows.contains(&229) && rows.len() < 100);
    }
}

/**************************************************************************************************/
