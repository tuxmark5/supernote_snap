use crate::Grid;

/**************************************************************************************************/

/// How far a stroke may stray from its chord, relative to its length.
const MAX_BEND: f64 = 0.08;

/// The steepest slope off an axis that still counts: about 17 degrees.
const MAX_SLOPE: f64 = 0.3;

/// The most that `MIN_BEND` allows, relative to the length of the stroke.
const MAX_SHORT_BEND: f64 = 0.3;

/// The bend in pixels that is fine even if it exceeds `MAX_BEND`, as short strokes tremble too.
const MIN_BEND: f64 = 10.0;

/// The shortest stroke that counts, relative to the distance between positions.
const MIN_LENGTH: f64 = 0.6;

/**************************************************************************************************/

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/**************************************************************************************************/

/// The horizontal or vertical line between two points of the grid that a stroke stands for, if any.
pub fn snap(stroke: &[Point], grid: &Grid) -> Option<[Point; 2]> {
    let (&a, &b) = (stroke.first()?, stroke.last()?);
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let length = dx.hypot(dy);

    if length < grid.pitch * MIN_LENGTH {
        return None;
    }

    let max_bend = (length * MAX_BEND).max(MIN_BEND.min(length * MAX_SHORT_BEND));
    let is_straight = stroke
        .iter()
        .all(|p| ((p.x - a.x) * dy - (p.y - a.y) * dx).abs() / length <= max_bend);

    if !is_straight {
        return None;
    }

    let middle = Point {
        x: (a.x + b.x) / 2.0,
        y: (a.y + b.y) / 2.0,
    };

    let line = if dy.abs() <= dx.abs() * MAX_SLOPE {
        let y = nearest(&grid.rows, middle.y);
        [a, b].map(|p| Point { x: nearest(&grid.columns, p.x), y })
    } else if dx.abs() <= dy.abs() * MAX_SLOPE {
        let x = nearest(&grid.columns, middle.x);
        [a, b].map(|p| Point { x, y: nearest(&grid.rows, p.y) })
    } else {
        return None;
    };

    (line[0] != line[1]).then_some(line)
}

/**************************************************************************************************/

fn nearest(positions: &[f64], to: f64) -> f64 {
    positions
        .iter()
        .copied()
        .min_by(|a, b| (a - to).abs().total_cmp(&(b - to).abs()))
        .unwrap_or(to)
}

/**************************************************************************************************/

#[cfg(test)]
mod tests {
    use super::*;

    fn grid(divisions: u32) -> Grid {
        let pitch = 59.0 / f64::from(divisions);
        let positions: Vec<_> = (0..20 * divisions).map(|i| 22.0 + pitch * f64::from(i)).collect();

        Grid {
            columns: positions.clone(),
            rows: positions,
            pitch,
        }
    }

    /// A stroke that bulges by `bend` in the middle.
    fn stroke(a: (f64, f64), b: (f64, f64), bend: f64) -> Vec<Point> {
        (0..50)
            .map(|i| {
                let t = i as f64 / 49.0;
                let bulge = bend * (t * std::f64::consts::PI).sin();

                Point {
                    x: a.0 + (b.0 - a.0) * t,
                    y: a.1 + (b.1 - a.1) * t + bulge,
                }
            })
            .collect()
    }

    fn line(a: (f64, f64), b: (f64, f64)) -> Option<[Point; 2]> {
        Some([a, b].map(|(x, y)| Point { x, y }))
    }

    #[test]
    fn snaps_both_axes_and_keeps_direction() {
        let horizontal = stroke((90.0, 130.0), (430.0, 155.0), 8.0);

        assert_eq!(
            snap(&horizontal, &grid(1)),
            line((81.0, 140.0), (435.0, 140.0))
        );

        let vertical = stroke((150.0, 600.0), (130.0, 210.0), 0.0);

        assert_eq!(
            snap(&vertical, &grid(1)),
            line((140.0, 612.0), (140.0, 199.0))
        );
    }

    #[test]
    fn tolerates_a_bump_in_a_short_line_but_not_an_arc() {
        let (a, b) = ((76.0, 148.0), (141.0, 142.0));
        let snapped = line((81.0, 140.0), (140.0, 140.0));

        assert_eq!(snap(&stroke(a, b, -8.0), &grid(1)), snapped);
        assert_eq!(snap(&stroke(a, b, -14.0), &grid(1)), None);
    }

    #[test]
    fn snaps_to_the_middle_of_cells() {
        let middle = stroke((83.0, 172.0), (112.0, 167.0), 2.0);
        assert_eq!(snap(&middle, &grid(2)), line((81.0, 169.5), (110.5, 169.5)));

        let arc = stroke((83.0, 172.0), (112.0, 167.0), 12.0);
        assert_eq!(snap(&arc, &grid(2)), None);
    }

    #[test]
    fn leaves_the_rest_alone() {
        assert_eq!(
            snap(&stroke((0.0, 0.0), (300.0, 300.0), 0.0), &grid(1)),
            None
        );

        assert_eq!(
            snap(&stroke((0.0, 0.0), (400.0, 0.0), 100.0), &grid(1)),
            None
        );

        assert_eq!(
            snap(&stroke((80.0, 80.0), (100.0, 80.0), 0.0), &grid(1)),
            None
        );

        assert_eq!(snap(&[], &grid(1)), None);
    }
}

/**************************************************************************************************/
