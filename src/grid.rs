use std::{fs::File, io::BufReader, path::Path};

use png::{ColorType, Decoder, DecodingError, Transformations};

/**************************************************************************************************/

/// How much a pixel has to differ from the background, out of 255.
const MIN_CONTRAST: u8 = 24;

/// The share of the page that a line has to cross.
const MIN_LINE: f64 = 0.6;

/**************************************************************************************************/

/// The positions of the grid lines on a page, in pixels.
#[derive(Debug, PartialEq)]
pub struct Grid {
    pub columns: Vec<f64>,
    pub rows: Vec<f64>,
}

impl Grid {
    /// Finds the grid of a template; `None` if it has none.
    pub fn from_png(path: &Path) -> Result<Option<Self>, DecodingError> {
        let mut decoder = Decoder::new(BufReader::new(File::open(path)?));
        decoder.set_transformations(Transformations::EXPAND | Transformations::STRIP_16);
        let mut reader = decoder.read_info()?;
        let size = reader.output_buffer_size().ok_or(DecodingError::LimitsExceeded)?;
        let mut data = vec![0; size];
        let info = reader.next_frame(&mut data)?;

        let (channels, has_alpha) = match info.color_type {
            ColorType::Grayscale | ColorType::Indexed => (1, false),
            ColorType::GrayscaleAlpha => (2, true),
            ColorType::Rgb => (3, false),
            ColorType::Rgba => (4, true),
        };

        // Templates are gray, so green alone will do. What is transparent shows the white page.
        let gray: Vec<u8> = data[..info.buffer_size()]
            .chunks_exact(channels)
            .map(|pixel| {
                let alpha = if has_alpha {
                    u32::from(pixel[channels - 1])
                } else {
                    255
                };

                let level = u32::from(pixel[if channels >= 3 { 1 } else { 0 }]);
                ((level * alpha + 255 * (255 - alpha)) / 255) as u8
            })
            .collect();

        Ok(Self::from_gray(&gray, info.width as usize))
    }

    fn from_gray(gray: &[u8], width: usize) -> Option<Self> {
        let mut histogram = [0_usize; 256];
        gray.iter().for_each(|&level| histogram[usize::from(level)] += 1);
        let background = (0..=255_u8).max_by_key(|&level| histogram[usize::from(level)])?;

        let height = gray.len() / width;
        let mut across = vec![0; height];
        let mut down = vec![0; width];

        for (y, row) in gray.chunks_exact(width).enumerate() {
            for (x, level) in row.iter().enumerate() {
                if level.abs_diff(background) >= MIN_CONTRAST {
                    across[y] += 1;
                    down[x] += 1;
                }
            }
        }

        let columns = lines(&down, height);
        let rows = lines(&across, width);
        (columns.len() > 1 && rows.len() > 1).then_some(Self { columns, rows })
    }

    /// The usual distance between lines.
    pub fn pitch(&self) -> f64 {
        let mut gaps: Vec<_> = [&self.columns, &self.rows]
            .into_iter()
            .flat_map(|lines| lines.windows(2).map(|pair| pair[1] - pair[0]))
            .collect();

        gaps.sort_by(f64::total_cmp);
        gaps.get(gaps.len() / 2).copied().unwrap_or(0.0)
    }
}

/**************************************************************************************************/

/// The centers of the lines, given how much ink there is at each position along one axis.
fn lines(ink: &[usize], length: usize) -> Vec<f64> {
    let is_line = |ink: usize| ink as f64 >= length as f64 * MIN_LINE;
    let mut start = 0;
    let mut lines = Vec::new();

    for run in ink.chunk_by(|&a, &b| is_line(a) == is_line(b)) {
        if is_line(run[0]) {
            lines.push(start as f64 + (run.len() - 1) as f64 / 2.0);
        }
        start += run.len();
    }

    lines
}

/**************************************************************************************************/

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: usize = 1404;
    const HEIGHT: usize = 1872;

    fn page(columns: bool) -> Vec<u8> {
        let mut page = vec![255; WIDTH * HEIGHT];
        for y in (50..HEIGHT).step_by(59) {
            page[y * WIDTH..][..WIDTH].fill(0);
        }
        if columns {
            for row in page.as_chunks_mut::<WIDTH>().0 {
                row[52..].iter_mut().step_by(59).for_each(|level| *level = 0);
            }
        }
        page
    }

    #[test]
    fn finds_lines_despite_other_marks() {
        let mut page = page(true);
        page[70 * WIDTH + 40..][..300].fill(0);
        page[110 * WIDTH..][..WIDTH].fill(0);
        let grid = Grid::from_gray(&page, WIDTH).unwrap();

        assert_eq!((grid.columns.len(), grid.rows.len()), (23, 31));
        assert_eq!(grid.columns[..2], [52.0, 111.0]);
        assert_eq!(grid.rows[..3], [50.0, 109.5, 168.0]);
        assert_eq!(grid.pitch(), 59.0);
    }

    #[test]
    fn needs_lines_both_ways() {
        assert_eq!(Grid::from_gray(&page(false), WIDTH), None);
        assert_eq!(Grid::from_gray(&vec![255; WIDTH * HEIGHT], WIDTH), None);
    }
}

/**************************************************************************************************/
