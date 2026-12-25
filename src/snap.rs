use crate::Grid;

/**************************************************************************************************/

/// The steepest slope off an axis that still counts: about 17 degrees.
const MAX_SLOPE: f64 = 0.3;

/// The shortest stroke that counts, relative to the distance between positions.
const MIN_LENGTH: f64 = 0.6;

/**************************************************************************************************/

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/**************************************************************************************************/

/// The line between two points of the grid that a stroke from `a` to `b` stands for, if any. It is horizontal or
/// vertical unless lines are free to go in any direction.
pub fn snap(a: Point, b: Point, grid: &Grid, is_free: bool) -> Option<[Point; 2]> {
    let (dx, dy) = (b.x - a.x, b.y - a.y);

    if dx.hypot(dy) < grid.pitch * MIN_LENGTH {
        return None;
    }

    let middle = Point {
        x: (a.x + b.x) / 2.0,
        y: (a.y + b.y) / 2.0,
    };

    let line = if is_free {
        [a, b].map(|p| Point {
            x: nearest(&grid.columns, p.x),
            y: nearest(&grid.rows, p.y),
        })
    } else if dy.abs() <= dx.abs() * MAX_SLOPE {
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

    fn snap(a: (f64, f64), b: (f64, f64), divisions: u32) -> Option<[(f64, f64); 2]> {
        let point = |(x, y)| Point { x, y };
        super::snap(point(a), point(b), &grid(divisions), false)
            .map(|line| line.map(|p| (p.x, p.y)))
    }

    #[test]
    fn joins_any_points_if_free() {
        let snap = |a: (f64, f64), b: (f64, f64)| {
            let point = |(x, y)| Point { x, y };
            super::snap(point(a), point(b), &grid(1), true).map(|line| line.map(|p| (p.x, p.y)))
        };

        assert_eq!(
            snap((90.0, 130.0), (430.0, 250.0)),
            Some([(81.0, 140.0), (435.0, 258.0)])
        );
        assert_eq!(
            snap((430.0, 150.0), (90.0, 130.0)),
            Some([(435.0, 140.0), (81.0, 140.0)])
        );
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
