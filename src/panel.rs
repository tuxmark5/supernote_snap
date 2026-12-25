//! The popover to choose settings with: what it shows, where it opens and what a tap on it does.

use crate::{
    Fill, Settings, Style,
    canvas::{BLACK, Canvas, Frame, WHITE},
    icon::{ICON, Picture},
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
const ROWS: usize = 3;

/// How many columns there are for the grid. Those after them are switches that go with any grid.
const GRIDS: usize = 3;

/// The space between the card and the choices at its sides.
const PADDING: f64 = 30.0;
const CARD_WIDTH: f64 = CELL_WIDTH * COLUMNS as f64 + PADDING * 2.0;
const CARD_HEIGHT: f64 = CELL_HEIGHT * ROWS as f64;
const CORNER: f64 = 12.0;

/// The space at each side of the card, for the pointer to the button.
const MARGIN: f64 = 34.0;

/// From the edge of the screen to the tip of the pointer, past the toolbar.
const TOOLBAR: f64 = 113.0;

/// How close the pointer may get to the corners of the card, and the card to the edge of the
/// screen.
const CLEARANCE: f64 = 24.0;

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

/// The panel with a row for the grid, one for the style and one for fills. Has space for the
/// pointer at both sides.
pub fn draw(settings: Settings) -> Canvas {
    let mut canvas = Canvas::new(WIDTH, HEIGHT);
    let whole = Frame::default();

    canvas.rect(whole, [MARGIN, 0.0, CARD_WIDTH, CARD_HEIGHT], CORNER, BLACK);

    let inside = [MARGIN + 2.0, 2.0, CARD_WIDTH - 4.0, CARD_HEIGHT - 4.0];
    canvas.rect(whole, inside, CORNER - 2.0, WHITE);

    for i in 0..(CARD_WIDTH / 6.0) as usize - 1 {
        let x = MARGIN + 6.0 + i as f64 * 6.0;

        for row in 1..ROWS {
            canvas.rect(
                whole,
                [x, CELL_HEIGHT * row as f64 - 1.0, 2.0, 2.0],
                0.0,
                BLACK,
            );
        }
    }

    for i in 1..(CELL_HEIGHT / 6.0) as usize - 1 {
        let x = MARGIN + PADDING + CELL_WIDTH * GRIDS as f64;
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
        let picture = Frame { x: x - half, y: y - half };

        choice.picture.draw(&mut canvas, picture);
    }

    canvas
}

/// What goes in the space at the side of the panel. Apart from the panel, as only this has to wait
/// for the tap on the button.
pub fn draw_pointer(pointer: Pointer) -> Canvas {
    let mut canvas = Canvas::new(MARGIN as usize, HEIGHT);
    let whole = Frame::default();

    let (tip, line) = if pointer.is_right {
        (MARGIN - 8.0, 0.0)
    } else {
        (8.0, 8.0)
    };

    canvas.circle(whole, [tip, pointer.y], 7.5, BLACK);
    let bounds = [line, pointer.y - 1.5, MARGIN - 8.0, 3.0];
    canvas.rect(whole, bounds, 0.0, BLACK);
    canvas
}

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

/// Where on the panel the picture of the pointer goes.
pub fn pointer_left(pointer: Pointer) -> usize {
    if pointer.is_right {
        WIDTH - MARGIN as usize
    } else {
        0
    }
}

/// The settings after a tap on the panel, if it hit anything.
pub fn tap(x: f64, y: f64, settings: Settings) -> Option<Settings> {
    let cell = |at: f64, size: f64| (at >= 0.0).then_some((at / size) as usize);
    let row = cell(y, CELL_HEIGHT)?;
    let column = cell(x - MARGIN - PADDING, CELL_WIDTH)?;

    choices(settings)
        .into_iter()
        .find(|choice| (choice.row, choice.column) == (row, column))
        .map(|choice| choice.settings)
}

/**************************************************************************************************/

fn choices(settings: Settings) -> Vec<Choice> {
    let grids = (0..GRIDS).map(|column| {
        let divisions = column as u32;

        Choice {
            row: 0,
            column,
            is_current: divisions == settings.divisions && settings.fill.is_none(),
            settings: Settings { divisions, fill: None, ..settings },
            picture: Picture::Grid(Settings { divisions, ..Settings::default() }),
        }
    });

    // What does not matter while nothing snaps turns that on. All of it ends filling.
    let on = Settings {
        divisions: settings.divisions.max(1),
        fill: None,
        ..settings
    };

    let toggle = |is_set: bool| !is_set || !settings.has_lines();

    let (is_free, is_tapping) = (toggle(settings.is_free), toggle(settings.is_tapping));
    let free = Settings { is_free: true, ..Settings::default() };

    let switches = [
        (
            settings.is_free && settings.fill.is_none(),
            Settings { is_free, ..on },
            Picture::Grid(free),
        ),
        (
            settings.is_tapping && settings.fill.is_none(),
            Settings { is_tapping, ..on },
            Picture::Taps,
        ),
    ];

    let switches = switches.into_iter().zip(GRIDS..).map(|(switch, column)| {
        let (is_current, settings, picture) = switch;

        Choice {
            row: 0,
            column,
            is_current,
            settings,
            picture,
        }
    });

    let styles = Style::ALL.into_iter().enumerate().map(|(column, style)| Choice {
        row: 1,
        column,
        is_current: style == settings.style && settings.fill.is_none(),
        settings: Settings { style, ..on },
        picture: Picture::Style(style),
    });

    let fills = Fill::ALL.into_iter().enumerate().map(|(column, fill)| {
        let is_current = settings.fill == Some(fill);

        Choice {
            row: 2,
            column,
            is_current,

            // Another tap goes back to what was there before.
            settings: Settings {
                fill: (!is_current).then_some(fill),
                ..settings
            },

            picture: Picture::Fill(fill),
        }
    });

    grids.chain(switches).chain(styles).chain(fills).collect()
}

/**************************************************************************************************/

#[cfg(test)]
mod tests {
    use super::*;

    /// A tap on the middle of a cell.
    fn tap_cell(row: usize, column: usize, settings: Settings) -> Option<Settings> {
        let x = MARGIN + PADDING + CELL_WIDTH * (column as f64 + 0.5);
        tap(x, CELL_HEIGHT * (row as f64 + 0.5), settings)
    }

    fn on(divisions: u32, style: Style) -> Settings {
        Settings { divisions, style, ..Settings::default() }
    }

    #[test]
    fn grid_and_style_are_independent() {
        let half = tap_cell(0, 2, on(1, Style::Dotted)).unwrap();
        assert_eq!(half, on(2, Style::Dotted));

        let double = tap_cell(1, 3, half).unwrap();
        assert_eq!(double, on(2, Style::Double));
        assert_eq!(tap_cell(0, 0, double), Some(on(0, Style::Double)));
    }

    #[test]
    fn choosing_a_style_turns_snapping_on() {
        let dashed = tap_cell(1, 1, Settings::default());
        assert_eq!(dashed, Some(on(1, Style::Dashed)));
    }

    #[test]
    fn switches_go_with_any_grid() {
        let free = tap_cell(0, 3, Settings::default()).unwrap();
        assert_eq!(free, Settings { is_free: true, ..on(1, Style::Solid) });

        let half = tap_cell(0, 2, free).unwrap();
        assert_eq!(half, Settings { divisions: 2, ..free });
        assert_eq!(tap_cell(0, 3, half), Some(on(2, Style::Solid)));

        let taps = tap_cell(0, 4, half).unwrap();
        assert_eq!(taps, Settings { is_tapping: true, ..half });
        assert_eq!(tap_cell(0, 4, taps), Some(half));

        // Taps turn it on if that has no effect yet.
        let off = tap_cell(0, 0, free).unwrap();
        assert_eq!(tap_cell(0, 3, off), Some(free));
    }

    #[test]
    fn fills_take_turns_with_lines() {
        let lines = Settings { is_free: true, ..on(2, Style::Dashed) };
        let gray = tap_cell(2, 1, lines).unwrap();
        assert_eq!(gray, Settings { fill: Some(Fill::LightGray), ..lines });
        assert!(gray.is_on() && !gray.has_lines());

        let black = tap_cell(2, 3, gray).unwrap();
        assert_eq!(black.fill, Some(Fill::Black));
        assert_eq!(tap_cell(2, 3, black), Some(lines));

        assert_eq!(tap_cell(1, 1, black), Some(lines));
        assert_eq!(tap_cell(0, 2, black), Some(lines));
        assert_eq!(tap_cell(0, 3, black), Some(lines));
        assert!(!tap_cell(0, 0, black).unwrap().is_on());

        let white = tap_cell(2, 0, Settings::default()).unwrap();
        assert!(white.is_on());
        assert_eq!(tap_cell(2, 0, white), Some(Settings::default()));
    }

    #[test]
    fn misses_do_nothing() {
        assert_eq!(tap_cell(2, 4, Settings::default()), None);
        assert_eq!(tap_cell(3, 0, Settings::default()), None);
        assert_eq!(tap(1.0, 50.0, Settings::default()), None);
        assert_eq!(tap(-5.0, -5.0, Settings::default()), None);
        assert_eq!(tap(WIDTH as f64 + 9.0, 50.0, Settings::default()), None);
    }

    #[test]
    fn opens_next_to_the_button() {
        let left = place(48.0, 700.0, 1872.0, 1404.0);
        assert_eq!((left.left, left.top), (113.0, 475.0));
        assert_eq!(left.pointer, Pointer { is_right: false, y: 225.0 });

        let low = place(48.0, 1252.0, 1872.0, 1404.0);
        assert_eq!((low.top, low.pointer.y), (930.0, 322.0));

        let right = place(1830.0, 10.0, 1872.0, 1404.0);
        assert_eq!(right.left + WIDTH as f64, 1872.0 - 113.0);
        assert_eq!(right.pointer, Pointer { is_right: true, y: 24.0 });
    }
}

/**************************************************************************************************/
