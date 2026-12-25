use crate::Point;

/**************************************************************************************************/

/// The distance between the lines of the 5 mm template, in pixels.
pub const PITCH: f64 = 59.0;

/**************************************************************************************************/

/// The positions that lines snap to, in pixels.
#[derive(Debug, PartialEq)]
pub struct Grid {
    pub columns: Vec<f64>,
    pub rows: Vec<f64>,

    /// The distance between two positions.
    pub pitch: f64,
}

impl Grid {
    /// The 5 mm template on a page of the Nomad, with each cell divided into `divisions` both ways;
    /// `None` for pages of any other size.
    pub fn new(width: u32, height: u32, divisions: u32) -> Option<Self> {
        // Where the template has its first line and how many there are, across and down.
        let ((left, columns), (top, rows)) = match (width, height) {
            (1404, 1872) => ((52, 23), (50, 31)),
            (1872, 1404) => ((50, 31), (53, 23)),
            _ => return None,
        };

        let divisions = divisions.max(1);
        let pitch = PITCH / f64::from(divisions);

        let positions = |first: u32, lines: u32| {
            (0..=(lines - 1) * divisions)
                .map(|i| f64::from(first) + pitch * f64::from(i))
                .collect()
        };

        Some(Self {
            columns: positions(left, columns),
            rows: positions(top, rows),
            pitch,
        })
    }

    /// The position that is closest.
    pub fn snap(&self, p: Point) -> Point { Point { x: self.snap_x(p.x), y: self.snap_y(p.y) } }

    pub fn snap_x(&self, x: f64) -> f64 { nearest(&self.columns, x) }

    pub fn snap_y(&self, y: f64) -> f64 { nearest(&self.rows, y) }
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

    #[test]
    fn matches_the_template() {
        let portrait = Grid::new(1404, 1872, 1).unwrap();
        assert_eq!(portrait.columns[..2], [52.0, 111.0]);
        assert_eq!(portrait.columns.last(), Some(&1350.0));
        assert_eq!(portrait.rows[..2], [50.0, 109.0]);
        assert_eq!(portrait.rows.last(), Some(&1820.0));

        let landscape = Grid::new(1872, 1404, 1).unwrap();
        assert_eq!(landscape.columns, portrait.rows);
        assert_eq!(landscape.rows[..2], [53.0, 112.0]);
        assert_eq!(landscape.rows.last(), Some(&1351.0));

        assert_eq!(Grid::new(1920, 2560, 1), None);
    }

    #[test]
    fn divides_cells() {
        let grid = Grid::new(1404, 1872, 2).unwrap();
        assert_eq!(grid.columns[..3], [52.0, 81.5, 111.0]);
        assert_eq!(grid.columns.last(), Some(&1350.0));
    }
}

/**************************************************************************************************/
