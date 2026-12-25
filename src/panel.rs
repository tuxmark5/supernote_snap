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

const COLUMNS: usize = 4;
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
    pub style: Style,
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

    for (row, column, choice) in choices(settings) {
        let x = MARGIN + PADDING + CELL_WIDTH * (column as f64 + 0.5);
        let y = CELL_HEIGHT * (row as f64 + 0.5);

        if choice == settings {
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

        if row == 0 {
            draw_grid(
                &mut canvas,
                picture,
                Settings { style: Style::Solid, ..choice },
            );
        } else {
            draw_line(&mut canvas, picture, [5.0, 43.0, 24.0], choice.style, BLACK);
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

    let (_, _, mut choice) =
        choices(settings).into_iter().find(|&(r, c, _)| (r, c) == (row, column))?;

    // A style is of no use while nothing snaps.
    if row == 1 {
        choice.divisions = choice.divisions.max(1);
    }

    Some(choice)
}

/**************************************************************************************************/

/// The icon for the toolbar.
pub fn icon(settings: Settings) -> Canvas {
    let mut canvas = Canvas::new(ICON, ICON);
    draw_grid(&mut canvas, Frame { x: 0.0, y: 0.0, scale: 1.0 }, settings);
    canvas
}

/**************************************************************************************************/

/// Row, column and the settings that each choice stands for.
fn choices(settings: Settings) -> Vec<(usize, usize, Settings)> {
    let grids = [0, 1, 2].map(|divisions| Settings { divisions, ..settings });
    let styles = [Style::Solid, Style::Dashed, Style::Dotted, Style::Double]
        .map(|style| Settings { style, ..settings });

    let row = |row, choices: &[Settings]| -> Vec<_> {
        choices
            .iter()
            .enumerate()
            .map(|(column, &choice)| (row, column, choice))
            .collect()
    };

    [row(0, &grids), row(1, &styles)].concat()
}

/**************************************************************************************************/

/// A piece of the grid with a line on it, white on black if lines snap.
fn draw_grid(canvas: &mut Canvas, frame: Frame, Settings { divisions, style }: Settings) {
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

        if !is_sample || at != row {
            canvas.rect(frame, [5.0, at - 1.0, 38.0, 2.0], 0.0, ink);
        }
    }

    if is_sample {
        canvas.rect(frame, [5.0, row - 9.0, 38.0, 18.0], 0.0, BLACK);
        draw_line(canvas, frame, [8.0, 40.0, row], style, ink);
        return;
    }

    let ends = if divisions == 2 {
        [[from, row], [to, row]]
    } else {
        canvas.rect(frame, [to - 3.0, from, 6.0, to - from + 3.0], 0.0, ink);
        [[from, to], [to, from]]
    };

    draw_line(canvas, frame, [from, to, row], Style::Solid, ink);

    for end in ends {
        canvas.circle(frame, end, 6.0, ink);
    }
}

/**************************************************************************************************/

/// A horizontal line from one position to another at a third one.
fn draw_line(canvas: &mut Canvas, frame: Frame, [from, to, at]: [f64; 3], style: Style, shade: u8) {
    let mut bar = |start: f64, end: f64, middle: f64, thickness: f64| {
        let bounds = [start, middle - thickness / 2.0, end - start, thickness];
        canvas.rect(frame, bounds, 0.0, shade);
    };

    let count = match style {
        Style::Solid => return bar(from - 3.0, to + 3.0, at, 6.0),
        Style::Double => {
            return [-4.5, 4.5].iter().for_each(|by| bar(from - 3.0, to + 3.0, at + by, 4.0));
        }
        Style::Dashed => 2.0_f64.max(((to - from) / 14.0).round()),
        Style::Dotted => 3.0_f64.max(((to - from) / 10.0).round()),
    };

    // Dashes take more of the length than gaps, dots less.
    let filled = if style == Style::Dashed { 0.65 } else { 0.55 };
    let period = (to - from + 6.0) / (count - 1.0 + filled);

    for i in 0..count as usize {
        let start = from - 3.0 + i as f64 * period;
        bar(start, start + period * filled, at, 6.0);
    }
}

/**************************************************************************************************/

#[cfg(test)]
mod tests {
    use super::*;

    const OFF: Settings = Settings { divisions: 0, style: Style::Solid };

    /// A tap on the middle of a cell.
    fn tap_cell(row: usize, column: usize, settings: Settings) -> Option<Settings> {
        let x = MARGIN + PADDING + CELL_WIDTH * (column as f64 + 0.5);
        tap(x, CELL_HEIGHT * (row as f64 + 0.5), settings)
    }

    #[test]
    fn grid_and_style_are_independent() {
        let half = tap_cell(0, 2, Settings { divisions: 1, style: Style::Dotted });
        assert_eq!(half, Some(Settings { divisions: 2, style: Style::Dotted }));

        let double = tap_cell(1, 3, half.unwrap());
        assert_eq!(
            double,
            Some(Settings { divisions: 2, style: Style::Double })
        );

        assert_eq!(tap_cell(0, 0, double.unwrap()).unwrap().divisions, 0);
    }

    #[test]
    fn choosing_a_style_turns_snapping_on() {
        let dashed = Settings { divisions: 1, style: Style::Dashed };
        assert_eq!(tap_cell(1, 1, OFF), Some(dashed));
    }

    #[test]
    fn misses_do_nothing() {
        assert_eq!(tap_cell(0, 3, OFF), None);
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
    fn icons_show_the_style_unless_off() {
        let icons = |divisions| {
            [Style::Solid, Style::Dashed, Style::Dotted, Style::Double]
                .map(|style| icon(Settings { divisions, style }).to_argb())
        };

        let mut all = [icons(0), icons(1), icons(2)].concat();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), 9);
    }
}

/**************************************************************************************************/
