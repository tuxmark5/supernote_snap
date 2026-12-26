use crate::{Point, Template};

/**************************************************************************************************/

/// Between the columns of the isometric template, and between two points in a column.
const ISOMETRIC_CELL: (f64, f64) = (52.0, 60.0);

/// The least difference between two lines of a grid, by far, and more than any error.
const TOLERANCE: f64 = 1e-3;

/**************************************************************************************************/

/// The points that lines snap to, in pixels.
#[derive(Debug, PartialEq)]
pub struct Grid {
    /// From left to right, then from top to bottom.
    points: Vec<Point>,

    /// The directions of its lines, of any length.
    pub axes: Vec<Point>,

    /// The distance between two points along a line.
    pub pitch: f64,
}

impl Grid {
    /// The template on a page of the Nomad, with each side of a cell divided into `divisions`;
    /// `None` for pages of any other size.
    pub fn new(template: Template, width: u32, height: u32, divisions: u32) -> Option<Self> {
        let divisions = divisions.max(1);

        let (points, axes) = match template {
            Template::Square | Template::Dots => (
                square(template, width, height, divisions)?,
                vec![(1.0, 0.0), (0.0, 1.0)],
            ),

            Template::Isometric => {
                let (across, down) = ISOMETRIC_CELL;
                let axes = vec![(0.0, down), (across, down / 2.0), (across, -down / 2.0)];
                (isometric(width, height, divisions)?, axes)
            }
        };

        Some(Self {
            points,
            axes: axes.into_iter().map(|(x, y)| Point { x, y }).collect(),
            pitch: template.pitch() / f64::from(divisions),
        })
    }

    /// The point that is closest.
    pub fn snap(&self, p: Point) -> Point {
        closest(self.points.iter(), |q| (q.x - p.x).hypot(q.y - p.y)).unwrap_or(p)
    }

    /// The points on the line of that direction which is closest to `p`.
    pub fn line(&self, p: Point, axis: Point) -> Vec<Point> {
        let offset = |q: Point| cross(axis, q);
        let from_p = |q: Point| (offset(q) - offset(p)).abs();

        let Some(on_line) = closest(self.points.iter(), from_p) else { return Vec::new() };
        let is_on_line = |q: &Point| (offset(*q) - offset(on_line)).abs() < TOLERANCE;
        self.points.iter().copied().filter(is_on_line).collect()
    }
}

/**************************************************************************************************/

/// The point with the least distance, and the first of those.
pub fn closest<'a>(
    points: impl Iterator<Item = &'a Point>,
    distance: impl Fn(Point) -> f64,
) -> Option<Point> {
    points
        .map(|&p| (p, distance(p)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(p, _)| p)
}

/// How far `p` is off the direction, times the length of that.
pub fn cross(axis: Point, p: Point) -> f64 { axis.x * p.y - axis.y * p.x }

/// How far `p` is in the direction, times the length of that.
pub fn dot(axis: Point, p: Point) -> f64 { axis.x * p.x + axis.y * p.y }

/**************************************************************************************************/

/// Triangles with one side upright. There is only a template for pages that lie on the side.
fn isometric(width: u32, height: u32, divisions: u32) -> Option<Vec<Point>> {
    if (width, height) != (1872, 1404) {
        return None;
    }

    let (across, down) = ISOMETRIC_CELL;
    let (across, down) = (across / f64::from(divisions), down / f64::from(divisions));
    let (width, height) = (f64::from(width), f64::from(height));

    // Not the column at the very edge, which would cut lines in half.
    let columns = (1..).map(|i| (i, f64::from(i) * across)).take_while(|(_, x)| *x < width);

    let points = columns.flat_map(|(i, x)| {
        // One of the points is halfway down. Every other column is moved by half a side.
        let any = height / 2.0 + f64::from(i % 2) * down / 2.0;
        let first = any - (any / down).floor() * down;
        (0..)
            .map(move |j| Point { x, y: first + f64::from(j) * down })
            .take_while(move |p| p.y < height)
    });

    Some(points.collect())
}

fn square(template: Template, width: u32, height: u32, divisions: u32) -> Option<Vec<Point>> {
    // Where the template has its first line and how many there are, across and down. The middle of
    // dots is between two pixels.
    let ((left, columns), (top, rows)) = match (template, width, height) {
        (Template::Dots, 1404, 1872) => ((22.5, 24), (21.5, 32)),
        (Template::Dots, 1872, 1404) => ((21.5, 32), (23.5, 24)),
        (_, 1404, 1872) => ((52.0, 23), (50.0, 31)),
        (_, 1872, 1404) => ((50.0, 31), (53.0, 23)),
        _ => return None,
    };

    let pitch = template.pitch() / f64::from(divisions);

    let positions = |first: f64, lines: u32| {
        (0..=(lines - 1) * divisions).map(move |i| first + pitch * f64::from(i))
    };

    let points =
        positions(left, columns).flat_map(|x| positions(top, rows).map(move |y| Point { x, y }));

    Some(points.collect())
}

/**************************************************************************************************/

#[cfg(test)]
mod tests {
    use super::*;

    fn point((x, y): (f64, f64)) -> Point { Point { x, y } }

    fn ends(points: &[Point]) -> [Point; 2] { [points[0], points[points.len() - 1]] }

    #[test]
    fn matches_the_square_template() {
        let portrait = Grid::new(Template::Square, 1404, 1872, 1).unwrap();
        assert_eq!(portrait.points.len(), 23 * 31);
        assert_eq!(portrait.points[1], point((52.0, 109.0)));
        assert_eq!(
            ends(&portrait.points),
            [(52.0, 50.0), (1350.0, 1820.0)].map(point)
        );

        let landscape = Grid::new(Template::Square, 1872, 1404, 1).unwrap();
        assert_eq!(landscape.points[1], point((50.0, 112.0)));
        assert_eq!(
            ends(&landscape.points),
            [(50.0, 53.0), (1820.0, 1351.0)].map(point)
        );

        assert_eq!(Grid::new(Template::Square, 1920, 2560, 1), None);
    }

    #[test]
    fn matches_the_dots() {
        for (size, first, last) in [
            ((1404, 1872), (22.5, 21.5), (1379.5, 1850.5)),
            ((1872, 1404), (21.5, 23.5), (1850.5, 1380.5)),
        ] {
            let grid = Grid::new(Template::Dots, size.0, size.1, 1).unwrap();
            assert_eq!(ends(&grid.points), [first, last].map(point));
            assert_eq!(grid.points.len(), 24 * 32);
            let size = (size.0 as i32, size.1 as i32);

            for p in &grid.points {
                let (x, y) = (p.x as i32, p.y as i32);
                assert!(Template::Dots.has_line(x, y, size));
                assert!(Template::Dots.has_line(x + 1, y + 1, size));
            }
        }
    }

    #[test]
    fn matches_the_isometric_template() {
        let grid = Grid::new(Template::Isometric, 1872, 1404, 1).unwrap();
        assert!(
            [(936.0, 702.0), (52.0, 732.0), (104.0, 702.0)]
                .map(point)
                .iter()
                .all(|p| grid.points.contains(p))
        );
        assert_eq!(
            ends(&grid.points),
            [(52.0, 12.0), (1820.0, 1392.0)].map(point)
        );
        assert_eq!(Grid::new(Template::Isometric, 1404, 1872, 1), None);
    }

    /// All points of the finer grid are on lines of the template: on a point or halfway.
    #[test]
    fn divides_sides() {
        let square = Grid::new(Template::Square, 1404, 1872, 2).unwrap();
        assert_eq!(square.points[1], point((52.0, 79.5)));

        let grid = Grid::new(Template::Isometric, 1872, 1404, 1).unwrap();
        let fine = Grid::new(Template::Isometric, 1872, 1404, 2).unwrap();
        assert!(grid.points.iter().all(|p| fine.points.contains(p)));

        let middles = fine.points.iter().filter(|p| !grid.points.contains(p));
        // Away from the edges, where the points around them are missing.
        let mut middles =
            middles.filter(|p| p.x > 60.0 && p.x < 1800.0 && p.y > 60.0 && p.y < 1340.0);

        assert!(middles.all(|p| {
            grid.axes.iter().any(|axis| {
                [0.5, -0.5].iter().all(|half| {
                    let end = Point {
                        x: p.x + axis.x * half,
                        y: p.y + axis.y * half,
                    };
                    grid.points.contains(&end)
                })
            })
        }));
    }

    #[test]
    fn finds_lines() {
        let grid = Grid::new(Template::Isometric, 1872, 1404, 1).unwrap();
        let [down, falling, rising] = grid.axes[..] else { panic!() };
        let near = point((930.0, 709.0));

        assert!(grid.line(near, down).iter().all(|p| p.x == 936.0));

        for axis in [falling, rising] {
            let line = grid.line(near, axis);
            assert!(line.contains(&point((936.0, 702.0))) && line.len() > 30);
            assert!(line.windows(2).all(|p| p[1].x - p[0].x == 52.0));
        }
    }
}

/**************************************************************************************************/
