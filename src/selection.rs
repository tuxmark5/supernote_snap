//! Moves of what is selected with the lasso.

use crate::{Grid, Line, Point};

/**************************************************************************************************/

/// How far off the grid lines still count as drawn on it. The note app is off by a pixel or two
/// once it has moved them.
const TOLERANCE: f64 = 3.0;

/**************************************************************************************************/

/// How far to move a selection from where it was, given where the user moved it: the closest place
/// where its lines are on the grid again. Takes the ends of its lines before and after, in the same
/// order. `half` is the finest grid that lines may have been drawn with.
///
/// `None` if there are no lines or if they did not just move.
pub fn align(before: &[Line], after: &[Line], grid: &Grid, half: &Grid) -> Option<Point> {
    let (from, to) = (before.first()?[0], after.first()?[0]);
    let way = minus(to, from);

    let has_moved = |(a, b): (&Point, &Point)| length(minus(minus(*b, *a), way)) <= TOLERANCE;

    if before.len() != after.len()
        || !before.as_flattened().iter().zip(after.as_flattened()).all(has_moved)
    {
        return None;
    }

    let closest = before
        .iter()
        .filter_map(|&line| Some((line[0], offset(line, half)?)))
        .min_by(|a, b| length(a.1).total_cmp(&length(b.1)));

    Some(match closest {
        // Never on the grid, such as after pasting.
        Some((start, offset)) if length(offset) > TOLERANCE => {
            minus(grid.snap(plus(start, way)), start)
        }

        // By whole cells, so that all of it stays on the grid it was on.
        _ => {
            let end = grid.snap(to);
            let steps = minus(end, grid.snap(minus(end, way)));
            plus(
                steps,
                closest.map_or(Point { x: 0.0, y: 0.0 }, |(_, offset)| offset),
            )
        }
    })
}

/**************************************************************************************************/

/// How far a line has to move for both of its ends to be on the grid, if there is such a place.
fn offset([a, b]: Line, grid: &Grid) -> Option<Point> {
    let offset = minus(grid.snap(a), a);
    let end = plus(b, offset);
    (a != b && length(minus(grid.snap(end), end)) <= TOLERANCE).then_some(offset)
}

fn plus(a: Point, b: Point) -> Point { Point { x: a.x + b.x, y: a.y + b.y } }

fn minus(a: Point, b: Point) -> Point { Point { x: a.x - b.x, y: a.y - b.y } }

fn length(p: Point) -> f64 { p.x.hypot(p.y) }

/**************************************************************************************************/

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Template;

    fn point((x, y): (f64, f64)) -> Point { Point { x, y } }

    fn moved(lines: &[Line], by: (f64, f64)) -> Vec<Line> {
        lines.iter().map(|line| line.map(|p| plus(p, point(by)))).collect()
    }

    /// Moves lines on a landscape page.
    fn snap(
        lines: &[Line],
        by: (f64, f64),
        template: Template,
        divisions: u32,
    ) -> Option<(f64, f64)> {
        let grid = |divisions| Grid::new(template, 1872, 1404, divisions).unwrap();
        let way = align(lines, &moved(lines, by), &grid(divisions), &grid(2))?;
        Some((way.x, way.y))
    }

    #[test]
    fn moves_by_cells() {
        let line = [(168.0, 702.0), (168.0, 1174.0)].map(point);
        assert_eq!(
            snap(&[line], (400.0, -93.0), Template::Square, 1),
            Some((413.0, -118.0))
        );
        assert_eq!(
            snap(&[line], (400.0, -93.0), Template::Square, 2),
            Some((413.0, -88.5))
        );
        assert_eq!(
            snap(&[line], (9.0, 20.0), Template::Square, 1),
            Some((0.0, 0.0))
        );
    }

    #[test]
    fn keeps_half_cells() {
        let line = [(168.0, 731.5), (404.0, 731.5)].map(point);
        assert_eq!(
            snap(&[line], (70.0, 50.0), Template::Square, 1),
            Some((59.0, 59.0))
        );
    }

    #[test]
    fn makes_up_for_errors() {
        let line = [(166.0, 703.0), (167.0, 1176.0)].map(point);
        assert_eq!(
            snap(&[line], (60.0, 1.0), Template::Square, 1),
            Some((61.0, -1.0))
        );
    }

    #[test]
    fn puts_pasted_lines_on_the_grid() {
        let on_grid = [
            [(168.0, 702.0), (168.0, 1174.0)].map(point),
            [(168.0, 702.0), (404.0, 702.0)].map(point),
        ];
        let pasted = moved(&on_grid, (17.0, 11.0));
        assert_eq!(
            snap(&pasted, (0.0, 0.0), Template::Square, 1),
            Some((-17.0, -11.0))
        );
        assert_eq!(
            snap(&pasted, (30.0, 0.0), Template::Square, 1),
            Some((42.0, -11.0))
        );
    }

    #[test]
    fn moves_other_lines_by_cells() {
        let line = [(100.0, 700.0), (147.0, 731.0)].map(point);
        assert_eq!(
            snap(&[line], (63.0, 5.0), Template::Square, 1),
            Some((59.0, 0.0))
        );
    }

    #[test]
    fn follows_the_template() {
        let line = [(104.0, 702.0), (156.0, 732.0)].map(point);
        assert_eq!(
            snap(&[line], (60.0, 40.0), Template::Isometric, 1),
            Some((52.0, 30.0))
        );

        let line = [(139.5, 141.5), (139.5, 200.5)].map(point);
        assert_eq!(
            snap(&[line], (60.0, 40.0), Template::Dots, 1),
            Some((59.0, 59.0))
        );
    }

    #[test]
    fn leaves_other_changes_alone() {
        let lines = [[(168.0, 702.0), (168.0, 1174.0)].map(point)];
        let larger = [[(150.0, 690.0), (150.0, 1300.0)].map(point)];
        let grid = Grid::new(Template::Square, 1872, 1404, 1).unwrap();
        assert_eq!(align(&lines, &larger, &grid, &grid), None);
        assert_eq!(align(&lines, &[], &grid, &grid), None);
        assert_eq!(align(&[], &[], &grid, &grid), None);
    }
}

/**************************************************************************************************/
