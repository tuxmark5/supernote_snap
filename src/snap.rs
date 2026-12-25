use crate::{
    Grid, Line, Point,
    grid::{closest, cross, dot},
};

/**************************************************************************************************/

/// The steepest slope off a direction of the grid that still counts: about 17 degrees.
const MAX_SLOPE: f64 = 0.3;

/// The shortest stroke that counts, relative to the distance between points.
const MIN_LENGTH: f64 = 0.6;

/**************************************************************************************************/

/// The line from a point of the grid to the one that `to` stands for, if that is another one.
/// Unless lines are free, it goes in the direction of the grid that is closest.
pub fn connect(from: Point, to: Point, grid: &Grid, is_free: bool) -> Option<Line> {
    let end = if is_free {
        grid.snap(to)
    } else {
        let (axis, _) = direction(from, to, grid)?;
        snap_along(to, axis, &grid.line(from, axis))?
    };

    (end != from).then_some([from, end])
}

/// Whether a stroke from `a` to `b` is too short for a line.
pub fn is_tap(a: Point, b: Point, grid: &Grid) -> bool {
    (b.x - a.x).hypot(b.y - a.y) < grid.pitch * MIN_LENGTH
}

/// The line between two points of the grid that a stroke from `a` to `b` stands for, if any. It
/// goes in a direction of the grid unless lines are free.
pub fn snap(a: Point, b: Point, grid: &Grid, is_free: bool) -> Option<Line> {
    if is_tap(a, b, grid) {
        return None;
    }

    let line = if is_free {
        [a, b].map(|p| grid.snap(p))
    } else {
        let (axis, slope) = direction(a, b, grid)?;

        if slope > MAX_SLOPE {
            return None;
        }

        let middle = Point {
            x: (a.x + b.x) / 2.0,
            y: (a.y + b.y) / 2.0,
        };

        let points = grid.line(middle, axis);
        [snap_along(a, axis, &points)?, snap_along(b, axis, &points)?]
    };

    (line[0] != line[1]).then_some(line)
}

/**************************************************************************************************/

/// The direction of the grid that is closest to the way from `a` to `b`, and the slope off it.
fn direction(a: Point, b: Point, grid: &Grid) -> Option<(Point, f64)> {
    let way = Point { x: b.x - a.x, y: b.y - a.y };

    grid.axes
        .iter()
        .map(|&axis| (axis, cross(axis, way).abs() / dot(axis, way).abs()))
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

/// Which of the points on a line is closest to `p`, only counting its direction.
fn snap_along(p: Point, axis: Point, points: &[Point]) -> Option<Point> {
    closest(points.iter(), |q| (dot(axis, q) - dot(axis, p)).abs())
}

/**************************************************************************************************/

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Template;

    /// How far the first point of the template is from (22, 22), where these tests have it.
    const SHIFT: (f64, f64) = (28.0, 31.0);

    fn grid(divisions: u32) -> Grid { Grid::new(Template::Square, 1872, 1404, divisions).unwrap() }

    fn point((x, y): (f64, f64)) -> Point { Point { x: x + SHIFT.0, y: y + SHIFT.1 } }

    fn place(p: Point) -> (f64, f64) { (p.x - SHIFT.0, p.y - SHIFT.1) }

    fn snap(a: (f64, f64), b: (f64, f64), divisions: u32) -> Option<[(f64, f64); 2]> {
        super::snap(point(a), point(b), &grid(divisions), false).map(|line| line.map(place))
    }

    #[test]
    fn joins_any_points_if_free() {
        let snap = |a: (f64, f64), b: (f64, f64)| {
            super::snap(point(a), point(b), &grid(1), true).map(|line| line.map(place))
        };

        let down = snap((90.0, 130.0), (430.0, 250.0));
        assert_eq!(down, Some([(81.0, 140.0), (435.0, 258.0)]));
        let flat = snap((430.0, 150.0), (90.0, 130.0));
        assert_eq!(flat, Some([(435.0, 140.0), (81.0, 140.0)]));
        assert_eq!(snap((62.0, 62.0), (100.0, 100.0)), None);
    }

    #[test]
    fn snaps_both_axes_and_keeps_direction() {
        assert_eq!(
            snap((90.0, 130.0), (430.0, 155.0), 1),
            Some([(81.0, 140.0), (435.0, 140.0)])
        );

        assert_eq!(
            snap((150.0, 600.0), (130.0, 210.0), 1),
            Some([(140.0, 612.0), (140.0, 199.0)])
        );
    }

    #[test]
    fn connects_points() {
        let connect = |to: (f64, f64), is_free| {
            super::connect(point((81.0, 140.0)), point(to), &grid(1), is_free)
                .map(|line| place(line[1]))
        };

        assert_eq!(connect((430.0, 250.0), true), Some((435.0, 258.0)));
        assert_eq!(connect((430.0, 250.0), false), Some((435.0, 140.0)));
        assert_eq!(connect((150.0, 20.0), false), Some((81.0, 22.0)));
        assert_eq!(connect((90.0, 150.0), true), None);
        assert_eq!(connect((90.0, 150.0), false), None);
    }

    #[test]
    fn snaps_to_the_middle_of_cells() {
        assert_eq!(
            snap((83.0, 172.0), (112.0, 167.0), 2),
            Some([(81.0, 169.5), (110.5, 169.5)])
        );
    }

    #[test]
    fn leaves_the_rest_alone() {
        assert_eq!(snap((0.0, 0.0), (300.0, 300.0), 1), None);
        assert_eq!(snap((80.0, 80.0), (100.0, 80.0), 1), None);
        assert_eq!(snap((80.0, 80.0), (80.0, 80.0), 1), None);
    }
}

/**************************************************************************************************/
