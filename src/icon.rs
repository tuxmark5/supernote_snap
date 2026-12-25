//! The pictures on the panel and in the toolbar.

use crate::{
    Fill, Settings, Style,
    canvas::{BLACK, Canvas, Frame, WHITE},
};

/**************************************************************************************************/

/// The size that the pictures are drawn for, and that of icons in the toolbar.
pub const ICON: usize = 48;

/**************************************************************************************************/

pub enum Picture {
    Grid(Settings),
    Style(Style),
    Taps,
    Fill(Fill),
}

impl Picture {
    pub fn draw(self, canvas: &mut Canvas, frame: Frame) {
        match self {
            Self::Grid(settings) => draw_grid(canvas, frame, settings),

            Self::Style(style) => {
                let line = [[5.0, 24.0], [43.0, 24.0]];
                draw_line(canvas, frame, line, style, BLACK);
            }

            Self::Taps => draw_taps(canvas, frame),

            Self::Fill(fill) => {
                canvas.rect(frame, [3.0, 3.0, 42.0, 42.0], 5.0, BLACK);
                draw_fill(canvas, frame, [6.0, 6.0, 36.0, 36.0], fill);
            }
        }
    }
}

/**************************************************************************************************/

/// The icon for the toolbar.
pub fn icon(settings: Settings) -> Canvas {
    let mut canvas = Canvas::new(ICON, ICON);
    let frame = Frame::default();

    if let Some(fill) = settings.fill {
        canvas.rect(frame, [1.0, 1.0, 46.0, 46.0], 6.0, BLACK);
        canvas.rect(frame, [8.0, 8.0, 32.0, 32.0], 0.0, WHITE);
        draw_fill(&mut canvas, frame, [11.0, 11.0, 26.0, 26.0], fill);
        return canvas;
    }

    let shown = Settings {
        is_free: settings.is_free && settings.is_on(),
        ..settings
    };

    draw_grid(&mut canvas, frame, shown);
    canvas
}

/**************************************************************************************************/

fn draw_fill(canvas: &mut Canvas, frame: Frame, bounds: [f64; 4], fill: Fill) {
    canvas.rect(frame, bounds, 0.0, WHITE);

    let count = match fill {
        Fill::White => 0,
        Fill::LightGray => 3,
        Fill::DarkGray => 7,
        Fill::Black => 16,
    };

    canvas.dither(frame, bounds, count);
}

/// A piece of the grid with a line on it, white on black if lines snap.
fn draw_grid(canvas: &mut Canvas, frame: Frame, settings: Settings) {
    let Settings { divisions, is_free, style, .. } = settings;
    let ink = if settings.is_on() { WHITE } else { BLACK };

    if settings.is_on() {
        canvas.rect(frame, [1.0, 1.0, 46.0, 46.0], 6.0, BLACK);
    }

    let (from, to) = if divisions == 2 {
        (10.0, 38.0)
    } else {
        (14.0, 34.0)
    };

    // A sample of any other style needs more room than the corner that stands for the grid.
    let is_sample = settings.is_on() && style != Style::Solid;
    let row = if divisions == 2 { 24.0 } else { to };

    for at in [from, to] {
        canvas.rect(frame, [at - 1.0, 5.0, 2.0, 38.0], 0.0, ink);

        if !is_sample || is_free || at != row {
            canvas.rect(frame, [5.0, at - 1.0, 38.0, 2.0], 0.0, ink);
        }
    }

    if is_sample {
        let (space, line) = if is_free {
            ([[8.0, 40.0], [40.0, 8.0]], [[11.0, 37.0], [37.0, 11.0]])
        } else {
            ([[5.0, row], [43.0, row]], [[8.0, row], [40.0, row]])
        };

        canvas.bar(frame, space, 18.0, BLACK);
        draw_line(canvas, frame, line, style, ink);
        return;
    }

    let (corners, middles) = ([[from, to], [to, from]], [[from, row], [to, row]]);

    let (line, ends) = match (is_free, divisions) {
        (true, _) => (corners, corners),
        (false, 2) => (middles, middles),

        // Two lines that meet in a corner.
        (false, _) => {
            canvas.rect(frame, [to - 3.0, from, 6.0, to - from + 3.0], 0.0, ink);
            (middles, corners)
        }
    };

    draw_line(canvas, frame, line, Style::Solid, ink);

    for end in ends {
        canvas.circle(frame, end, 6.0, ink);
    }
}

/// A line between two points, and a bit beyond them.
fn draw_line(canvas: &mut Canvas, frame: Frame, [a, b]: [[f64; 2]; 2], style: Style, shade: u8) {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx.hypot(dy);
    let (dx, dy) = (dx / length, dy / length);

    // Takes places along the line and how far from it.
    let mut bar = |start: f64, end: f64, across: f64, thickness: f64| {
        let point = |along: f64| {
            [
                a[0] + along * dx - across * dy,
                a[1] + along * dy + across * dx,
            ]
        };

        canvas.bar(frame, [point(start), point(end)], thickness, shade);
    };

    let count = match style {
        Style::Solid => return bar(-3.0, length + 3.0, 0.0, 6.0),

        Style::Double => {
            return [-4.5, 4.5].iter().for_each(|&by| bar(-3.0, length + 3.0, by, 4.0));
        }

        Style::Dashed => 2.0_f64.max((length / 14.0).round()),
        Style::Dotted => 3.0_f64.max((length / 10.0).round()),
    };

    // Dashes take more of the length than gaps, dots less.
    let filled = if style == Style::Dashed { 0.65 } else { 0.55 };
    let period = (length + 6.0) / (count - 1.0 + filled);

    for i in 0..count as usize {
        let start = i as f64 * period - 3.0;
        bar(start, start + period * filled, 0.0, 6.0);
    }
}

/// Two points with a line to come between them.
fn draw_taps(canvas: &mut Canvas, frame: Frame) {
    for (at, radius) in [
        (9.0, 7.0),
        (19.0, 1.5),
        (24.0, 1.5),
        (29.0, 1.5),
        (39.0, 7.0),
    ] {
        canvas.circle(frame, [at, 48.0 - at], radius, BLACK);
    }
}

/**************************************************************************************************/

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_show_the_settings_unless_off() {
        let icons = |divisions, is_free| {
            Style::ALL.map(|style| {
                icon(Settings {
                    divisions,
                    is_free,
                    style,
                    ..Settings::default()
                })
                .to_argb()
            })
        };

        let mut all: Vec<_> = (0..3)
            .flat_map(|divisions| [icons(divisions, false), icons(divisions, true)])
            .flatten()
            .collect();

        let fills = Fill::ALL.map(|fill| Settings { fill: Some(fill), ..Settings::default() });
        all.extend(fills.map(|settings| icon(settings).to_argb()));

        all.sort();
        all.dedup();
        assert_eq!(all.len(), 21);
    }
}

/**************************************************************************************************/
