use crate::{
    Style,
    canvas::{BLACK, Canvas, Frame, WHITE},
};

/**************************************************************************************************/

// The looks are those of the note app's own popovers.

/// The circle around a choice.
const RADIUS: f64 = 43.5;

/// The distance between the middles of choices.
const CELL_WIDTH: f64 = 130.0;
const CELL_HEIGHT: f64 = 150.0;

/// How many dots make the circle around a choice that is not in use.
const DOTS: usize = 48;

const COLUMNS: usize = 5;

/// The column of the choice whether lines may go in any direction.
const DIRECTION: usize = 3;

/// The column of the choice whether taps on two points make a line.
const TAPS: usize = 4;

const ROWS: usize = 2;

/// The space between the card and the choices at its sides.
const PADDING: f64 = 30.0;
const CARD_WIDTH: f64 = CELL_WIDTH * COLUMNS as f64 + PADDING * 2.0;
const CARD_HEIGHT: f64 = CELL_HEIGHT * ROWS as f64;
const CORNER: f64 = 12.0;

/// The space at each side of the card, for the pointer to the button.
const MARGIN: f64 = 34.0;

/// From the edge of the screen to the tip of the pointer, past the toolbar.
const TOOLBAR: f64 = 113.0;

/// How close the pointer may get to the corners of the card, and the card to the edge of the screen.
const CLEARANCE: f64 = 24.0;

/// The size that the pictures are drawn for, and that of icons in the toolbar.
pub const ICON: usize = 48;

pub const WIDTH: usize = (CARD_WIDTH + MARGIN * 2.0) as usize;
pub const HEIGHT: usize = CARD_HEIGHT as usize;

/**************************************************************************************************/

/// Where to show the panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub left: f64,
    pub top: f64,
    pub pointer: Pointer,
}

/**************************************************************************************************/

/// What connects the panel with the button.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pointer {
    pub is_right: bool,
    /// From the top of the panel.
    pub y: f64,
}

/**************************************************************************************************/

/// What the user can choose.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// Into how many parts to divide the cells of the grid; 0 leaves strokes alone.
    pub divisions: u32,

    /// Whether lines may go in any direction.
    pub is_free: bool,

    /// Whether taps on two points make a line, too.
    pub is_tapping: bool,

    pub style: Style,
}

/**************************************************************************************************/

/// Something to tap on.
struct Choice {
    row: usize,
    column: usize,
    is_current: bool,

    /// What to use after a tap.
    settings: Settings,

    /// What to show.
    picture: Picture,
}

/**************************************************************************************************/

enum Picture {
    Grid(Settings),
    Style(Style),
    Taps,
}

/**************************************************************************************************/

/// Where a touch is on the screen, given the quarter turns of the screen and its size as turned. The host
/// reports touches as if the screen was upright.
pub fn turn(x: f64, y: f64, quarters: u32, screen_width: f64, screen_height: f64) -> (f64, f64) {
    match quarters % 4 {
        0 => (x, y),
        1 => (y, screen_height - x),
        2 => (screen_width - x, screen_height - y),
        _ => (screen_width - y, x),
    }
}

/**************************************************************************************************/

/// The place next to a button that was tapped at `x` and `y`.
pub fn place(x: f64, y: f64, screen_width: f64, screen_height: f64) -> Place {
    let is_right = x > screen_width / 2.0;

    // Buttons in the middle of the screen are about as wide as the toolbar at its sides.
    let left = if is_right {
        (x - TOOLBAR / 2.0).min(screen_width - TOOLBAR) - WIDTH as f64
    } else {
        (x + TOOLBAR / 2.0).max(TOOLBAR)
    };

    let lowest = (screen_height - CARD_HEIGHT - CLEARANCE).max(CLEARANCE);
    let top = (y - CARD_HEIGHT / 2.0).clamp(CLEARANCE, lowest).round();

    Place {
        left: left.round(),
        top,
        pointer: Pointer {
            is_right,
            y: (y - top).clamp(CLEARANCE, CARD_HEIGHT - CLEARANCE),
        },
    }
}

/**************************************************************************************************/

/// The panel with a row for the grid and one for the style. Has space for the pointer at both sides.
pub fn draw(settings: Settings) -> Canvas {
    let mut canvas = Canvas::new(WIDTH, HEIGHT);
    let whole = Frame { x: 0.0, y: 0.0, scale: 1.0 };

    canvas.rect(whole, [MARGIN, 0.0, CARD_WIDTH, CARD_HEIGHT], CORNER, BLACK);

    let inside = [MARGIN + 2.0, 2.0, CARD_WIDTH - 4.0, CARD_HEIGHT - 4.0];
    canvas.rect(whole, inside, CORNER - 2.0, WHITE);

    for i in 0..(CARD_WIDTH / 6.0) as usize - 1 {
        let x = MARGIN + 6.0 + i as f64 * 6.0;
        canvas.rect(whole, [x, CELL_HEIGHT - 1.0, 2.0, 2.0], 0.0, BLACK);
    }

    // What is right of this goes with any grid.
    for i in 1..(CELL_HEIGHT / 6.0) as usize - 1 {
        let x = MARGIN + PADDING + CELL_WIDTH * DIRECTION as f64;
        canvas.rect(whole, [x - 1.0, i as f64 * 6.0, 2.0, 2.0], 0.0, BLACK);
    }

    for choice in choices(settings) {
        let x = MARGIN + PADDING + CELL_WIDTH * (choice.column as f64 + 0.5);
        let y = CELL_HEIGHT * (choice.row as f64 + 0.5);

        if choice.is_current {
            canvas.circle(whole, [x, y], RADIUS, BLACK);
            canvas.circle(whole, [x, y], RADIUS - 5.0, WHITE);
        } else {
            for i in 0..DOTS {
                let (sin, cos) = (std::f64::consts::TAU * i as f64 / DOTS as f64).sin_cos();
                let radius = RADIUS - 1.0;
                canvas.circle(whole, [x + cos * radius, y + sin * radius], 1.2, BLACK);
            }
        }

        let half = ICON as f64 / 2.0;
        let picture = Frame { x: x - half, y: y - half, scale: 1.0 };

        match choice.picture {
            Picture::Grid(shown) => draw_grid(&mut canvas, picture, shown),
            Picture::Taps => draw_taps(&mut canvas, picture),
            Picture::Style(style) => {
                draw_line(
                    &mut canvas,
                    picture,
                    [[5.0, 24.0], [43.0, 24.0]],
                    style,
                    BLACK,
                );
            }
        }
    }

    canvas
}

/**************************************************************************************************/

/// What goes in the space at the side of the panel. Apart from the panel, as only this has to wait for
/// the tap on the button.
pub fn draw_pointer(pointer: Pointer) -> Canvas {
    let mut canvas = Canvas::new(MARGIN as usize, HEIGHT);
    let whole = Frame { x: 0.0, y: 0.0, scale: 1.0 };
    let (tip, line) = if pointer.is_right {
        (MARGIN - 8.0, 0.0)
    } else {
        (8.0, 8.0)
    };

    canvas.circle(whole, [tip, pointer.y], 7.5, BLACK);
    canvas.rect(
        whole,
        [line, pointer.y - 1.5, MARGIN - 8.0, 3.0],
        0.0,
        BLACK,
    );
    canvas
}

/**************************************************************************************************/

/// The settings after a tap on the panel, if it hit anything.
pub fn tap(x: f64, y: f64, settings: Settings) -> Option<Settings> {
    let cell = |at: f64, size: f64| (at >= 0.0).then_some((at / size) as usize);
    let (row, column) = (
        cell(y, CELL_HEIGHT)?,
        cell(x - MARGIN - PADDING, CELL_WIDTH)?,
    );

    choices(settings)
        .into_iter()
        .find(|choice| (choice.row, choice.column) == (row, column))
        .map(|choice| choice.settings)
}

/**************************************************************************************************/

/// The icon for the toolbar.
pub fn icon(settings: Settings) -> Canvas {
    let mut canvas = Canvas::new(ICON, ICON);
    let shown = Settings {
        is_free: settings.is_free && settings.divisions > 0,
        ..settings
    };
    draw_grid(&mut canvas, Frame { x: 0.0, y: 0.0, scale: 1.0 }, shown);
    canvas
}

/**************************************************************************************************/

fn choices(settings: Settings) -> Vec<Choice> {
    let plain = Settings {
        divisions: 0,
        is_free: false,
        is_tapping: false,
        style: Style::Solid,
    };

    let grids = (0..DIRECTION).map(|column| {
        let divisions = column as u32;

        Choice {
            row: 0,
            column,
            is_current: divisions == settings.divisions,
            settings: Settings { divisions, ..settings },
            picture: Picture::Grid(Settings { divisions, ..plain }),
        }
    });

    // What does not matter while nothing snaps turns that on.
    let on = Settings {
        divisions: settings.divisions.max(1),
        ..settings
    };

    let direction = Choice {
        row: 0,
        column: DIRECTION,
        is_current: settings.is_free,
        settings: Settings {
            is_free: !settings.is_free || settings.divisions == 0,
            ..on
        },
        picture: Picture::Grid(Settings { is_free: true, ..plain }),
    };

    let taps = Choice {
        row: 0,
        column: TAPS,
        is_current: settings.is_tapping,
        settings: Settings {
            is_tapping: !settings.is_tapping || settings.divisions == 0,
            ..on
        },
        picture: Picture::Taps,
    };

    let styles = [Style::Solid, Style::Dashed, Style::Dotted, Style::Double]
        .into_iter()
        .enumerate()
        .map(|(column, style)| Choice {
            row: 1,
            column,
            is_current: style == settings.style,
            settings: Settings { style, ..on },
            picture: Picture::Style(style),
        });

    grids.chain([direction, taps]).chain(styles).collect()
}

/**************************************************************************************************/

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

/// A piece of the grid with a line on it, white on black if lines snap.
fn draw_grid(canvas: &mut Canvas, frame: Frame, settings: Settings) {
    let Settings { divisions, is_free, style, .. } = settings;
    let ink = if divisions == 0 { BLACK } else { WHITE };

    if divisions > 0 {
        canvas.rect(frame, [1.0, 1.0, 46.0, 46.0], 6.0, BLACK);
    }

    let (from, to) = if divisions == 2 {
        (10.0, 38.0)
    } else {
        (14.0, 34.0)
    };

    // A sample of any other style needs more room than the corner that stands for the grid.
    let is_sample = divisions > 0 && style != Style::Solid;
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

    let ends = if is_free {
        [[from, to], [to, from]]
    } else if divisions == 2 {
        [[from, row], [to, row]]
    } else {
        canvas.rect(frame, [to - 3.0, from, 6.0, to - from + 3.0], 0.0, ink);
        [[from, to], [to, from]]
    };

    let line = if is_free {
        ends
    } else {
        [[from, row], [to, row]]
    };
    draw_line(canvas, frame, line, Style::Solid, ink);

    for end in ends {
        canvas.circle(frame, end, 6.0, ink);
    }
}

/**************************************************************************************************/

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

/**************************************************************************************************/

#[cfg(test)]
mod tests {
    use super::*;

    const OFF: Settings = Settings {
        divisions: 0,
        is_free: false,
        is_tapping: false,
        style: Style::Solid,
    };

    /// A tap on the middle of a cell.
    fn tap_cell(row: usize, column: usize, settings: Settings) -> Option<Settings> {
        let x = MARGIN + PADDING + CELL_WIDTH * (column as f64 + 0.5);
        tap(x, CELL_HEIGHT * (row as f64 + 0.5), settings)
    }

    #[test]
    fn grid_and_style_are_independent() {
        let half = tap_cell(
            0,
            2,
            Settings {
                divisions: 1,
                style: Style::Dotted,
                ..OFF
            },
        );
        assert_eq!(
            half,
            Some(Settings {
                divisions: 2,
                style: Style::Dotted,
                ..OFF
            })
        );

        let double = tap_cell(1, 3, half.unwrap());
        assert_eq!(
            double,
            Some(Settings {
                divisions: 2,
                style: Style::Double,
                ..OFF
            })
        );

        assert_eq!(tap_cell(0, 0, double.unwrap()).unwrap().divisions, 0);
    }

    #[test]
    fn choosing_a_style_turns_snapping_on() {
        let dashed = Settings {
            divisions: 1,
            style: Style::Dashed,
            ..OFF
        };
        assert_eq!(tap_cell(1, 1, OFF), Some(dashed));
    }

    #[test]
    fn switches_go_with_any_grid() {
        let free = tap_cell(0, 3, OFF).unwrap();
        assert_eq!(free, Settings { divisions: 1, is_free: true, ..OFF });

        let half = tap_cell(0, 2, free).unwrap();
        assert_eq!(half, Settings { divisions: 2, ..free });
        assert_eq!(
            tap_cell(0, 3, half),
            Some(Settings { is_free: false, ..half })
        );

        let taps = tap_cell(0, 4, half).unwrap();
        assert_eq!(taps, Settings { is_tapping: true, ..half });
        assert_eq!(tap_cell(0, 4, taps), Some(half));

        // Taps turn it on if that has no effect yet.
        let off = tap_cell(0, 0, free).unwrap();
        assert_eq!(tap_cell(0, 3, off), Some(free));
    }

    #[test]
    fn misses_do_nothing() {
        assert_eq!(tap_cell(2, 3, OFF), None);
        assert_eq!(tap(1.0, 50.0, OFF), None);
        assert_eq!(tap(-5.0, -5.0, OFF), None);
        assert_eq!(tap(WIDTH as f64 + 9.0, 50.0, OFF), None);
    }

    #[test]
    fn turns_touches_with_the_screen() {
        assert_eq!(turn(48.0, 1252.0, 0, 1404.0, 1872.0), (48.0, 1252.0));
        assert_eq!(turn(152.0, 48.0, 1, 1872.0, 1404.0), (48.0, 1252.0));
        assert_eq!(turn(1356.0, 620.0, 2, 1404.0, 1872.0), (48.0, 1252.0));
        assert_eq!(turn(1252.0, 1824.0, 3, 1872.0, 1404.0), (48.0, 1252.0));
    }

    #[test]
    fn opens_next_to_the_button() {
        let left = place(48.0, 700.0, 1872.0, 1404.0);
        assert_eq!((left.left, left.top), (113.0, 550.0));
        assert_eq!(left.pointer, Pointer { is_right: false, y: 150.0 });

        let low = place(48.0, 1252.0, 1872.0, 1404.0);
        assert_eq!((low.top, low.pointer.y), (1080.0, 172.0));

        let right = place(1830.0, 10.0, 1872.0, 1404.0);
        assert_eq!(right.left + WIDTH as f64, 1872.0 - 113.0);
        assert_eq!(right.pointer, Pointer { is_right: true, y: 24.0 });
    }

    #[test]
    fn icons_show_the_settings_unless_off() {
        let icons = |divisions, is_free| {
            [Style::Solid, Style::Dashed, Style::Dotted, Style::Double]
                .map(|style| icon(Settings { divisions, is_free, style, ..OFF }).to_argb())
        };

        let mut all: Vec<_> = (0..3)
            .flat_map(|divisions| [icons(divisions, false), icons(divisions, true)])
            .flatten()
            .collect();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), 17);
    }
}

/**************************************************************************************************/
