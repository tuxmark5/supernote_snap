/// In which order the pixels of a square get black as it gets darker.
const DITHER: [[u32; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

/// How finely to divide pixels in each direction, for smooth edges.
const SAMPLES: usize = 4;

pub const BLACK: u8 = 0;
pub const WHITE: u8 = 255;

/**************************************************************************************************/

/// Where a part of a canvas begins that has coordinates of its own.
#[derive(Clone, Copy, Debug, Default)]
pub struct Frame {
    pub x: f64,
    pub y: f64,
}

/**************************************************************************************************/

/// An image in shades of gray, transparent where nothing was drawn.
pub struct Canvas {
    width: usize,

    /// Shade and opacity.
    pixels: Vec<(f64, f64)>,
}

impl Canvas {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            pixels: vec![(0.0, 0.0); width * height],
        }
    }

    /// Fills a bar between two points.
    pub fn bar(&mut self, frame: Frame, [a, b]: [[f64; 2]; 2], thickness: f64, shade: u8) {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let (length, half) = (dx.hypot(dy), thickness / 2.0);
        let (left, top) = (a[0].min(b[0]) - half, a[1].min(b[1]) - half);
        let bounds = [left, top, dx.abs() + thickness, dy.abs() + thickness];

        self.fill(frame, bounds, shade, |x, y| {
            let (x, y) = (x - a[0], y - a[1]);
            let (along, across) = ((x * dx + y * dy) / length, (y * dx - x * dy) / length);
            (0.0..=length).contains(&along) && across.abs() <= half
        });
    }

    pub fn circle(&mut self, frame: Frame, [x, y]: [f64; 2], radius: f64, shade: u8) {
        let bounds = [x - radius, y - radius, radius * 2.0, radius * 2.0];
        self.rect(frame, bounds, radius, shade);
    }

    /// Makes that many of 16 pixels of a rectangle black, as the ink has no gray.
    pub fn dither(&mut self, frame: Frame, [x, y, width, height]: [f64; 4], count: u32) {
        let end = |at: f64| at.round() as usize;
        let (rows, columns) = (
            end(frame.y + y)..end(frame.y + y + height),
            end(frame.x + x)..end(frame.x + x + width),
        );

        for (row, column) in rows.flat_map(|row| columns.clone().map(move |column| (row, column))) {
            if DITHER[row % 4][column % 4] < count {
                self.pixels[row * self.width + column] = (f64::from(BLACK), 1.0);
            }
        }
    }

    /// Fills a rectangle whose corners are rounded by `radius`.
    pub fn rect(&mut self, frame: Frame, [x, y, width, height]: [f64; 4], radius: f64, shade: u8) {
        let (center_x, center_y) = (x + width / 2.0, y + height / 2.0);

        self.fill(frame, [x, y, width, height], shade, |x, y| {
            let dx = ((x - center_x).abs() - width / 2.0 + radius).max(0.0);
            let dy = ((y - center_y).abs() - height / 2.0 + radius).max(0.0);
            dx.hypot(dy) <= radius || (radius == 0.0 && dx == 0.0 && dy == 0.0)
        });
    }

    /// The opaque pixels, and whether they are black rather than white.
    pub fn dots(&self) -> impl Iterator<Item = (i32, i32, bool)> {
        let pixels = self.pixels.iter().enumerate().filter(|(_, (_, opacity))| *opacity >= 0.5);

        pixels.map(|(at, (shade, _))| {
            let (x, y) = (at % self.width, at / self.width);
            (x as i32, y as i32, *shade < 128.0)
        })
    }

    /// The pixels as Android's `Color`: alpha, red, green and blue.
    pub fn to_argb(&self) -> Vec<i32> {
        self.pixels
            .iter()
            .map(|&(shade, opacity)| {
                let [shade, alpha] = [shade, opacity * 255.0].map(|n| n.round() as u8);
                i32::from_be_bytes([alpha, shade, shade, shade])
            })
            .collect()
    }

    fn fill(
        &mut self,
        frame: Frame,
        [x, y, width, height]: [f64; 4],
        shade: u8,
        is_inside: impl Fn(f64, f64) -> bool,
    ) {
        let rows = self.pixels.len() / self.width;
        let first = |at: f64, offset: f64| (offset + at).floor().max(0.0) as usize;

        let last = |at: f64, offset: f64, limit: usize| {
            ((offset + at).ceil().max(0.0) as usize).min(limit)
        };

        for row in first(y, frame.y)..last(y + height, frame.y, rows) {
            for column in first(x, frame.x)..last(x + width, frame.x, self.width) {
                let is_covered = |x: f64, y: f64| {
                    let (x, y) = (column as f64 + x, row as f64 + y);
                    is_inside(x - frame.x, y - frame.y)
                };

                // Shapes have no dents, so most pixels do not need all the samples.
                let corners = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)];

                if corners.iter().all(|&(x, y)| is_covered(x, y)) {
                    self.pixels[row * self.width + column] = (f64::from(shade), 1.0);
                    continue;
                }

                let sample = |i: usize| (i as f64 + 0.5) / SAMPLES as f64;

                let hits = (0..SAMPLES * SAMPLES)
                    .filter(|i| is_covered(sample(i % SAMPLES), sample(i / SAMPLES)))
                    .count();

                if hits > 0 {
                    let cover = hits as f64 / (SAMPLES * SAMPLES) as f64;
                    let (below, opacity) = self.pixels[row * self.width + column];
                    let total = cover + opacity * (1.0 - cover);
                    let mixed = f64::from(shade) * cover + below * opacity * (1.0 - cover);
                    self.pixels[row * self.width + column] = (mixed / total, total);
                }
            }
        }
    }
}

/**************************************************************************************************/
