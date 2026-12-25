//! Draws lines without a pen, to test a build with the feature `replay` on the tablet: snapping has
//! to be on and the note open upright on its left side. `setprop debug.linesnap.replay
//! ID:LINES:MILLISECONDS:PATTERN` starts it, with a new number as the id and the time from one line
//! to the next. The patterns:
//!
//! - 0, or none: a line in each column of the grid.
//! - 1: each line starts in one column and jumps to the next, every time a little earlier. Only
//!   every other column is used.
//! - 2: the second of four lines jumps from the second column to the third, and the next one is
//!   drawn where it was erased.
//! - 3: diagonal lines, which take snapping in any direction.
//! - 4: two taps for each line, which take that setting.
//! - 5: lines in each direction of the isometric template.
//! - 6: the sides of up to four shapes on it, one after the other.
//! - 7: taps into those and, last, next to them. That takes something to fill with.

use std::{ffi::CStr, thread, time::Duration};

use supernote_ink::{HEIGHT, Sample, WIDTH, now};

/**************************************************************************************************/

const PROPERTY: &CStr = c"debug.linesnap.replay";
const SAMPLE_TIME: Duration = Duration::from_millis(2);

/**************************************************************************************************/

unsafe extern "C" {
    fn __system_property_get(name: *const libc::c_char, value: *mut libc::c_char) -> libc::c_int;
}

/**************************************************************************************************/

#[derive(Default)]
pub struct Replay {
    started: String,
    begin: Duration,
    lines: u32,
    line_time: Duration,
    pattern: u32,
}

impl Replay {
    pub fn new() -> Self { Self { started: property(), ..Self::default() } }

    /// Takes the place of the pen while it lasts. Returns whether it does.
    pub fn read(&mut self, samples: &mut Vec<Sample>) -> bool {
        let property = property();

        if property != self.started {
            let mut numbers = property.split(':').skip(1).map_while(|n| n.parse::<u32>().ok());
            self.lines = numbers.next().unwrap_or(0);
            self.line_time = Duration::from_millis(numbers.next().unwrap_or(320).max(20).into());
            self.pattern = numbers.next().unwrap_or(0);
            self.started = property;
            self.begin = now();
        }

        if self.lines == 0 {
            return false;
        }

        let time = now() - self.begin;
        let stroke_time = self.line_time * 6 / 10;
        let line = (time.as_micros() / self.line_time.as_micros()) as u32;

        if line >= self.lines {
            self.lines = 0;
            return false;
        }

        thread::sleep(SAMPLE_TIME);
        let part = time - self.line_time * line;
        let along = (part.as_secs_f64() / stroke_time.as_secs_f64()).min(1.0);
        let jump = (60.0 * along) as i32;
        let line = line as i32;

        // Between its columns, and from there to where the line begins.
        let column = 3 + line;
        let isometric_y = 462 + 30 * (column % 2);

        // The shapes: their left corner, and the way to each of the others.
        let left = 208 + 416 * (line / 4);
        let corner = |n: i32| [(0, 0), (156, -90), (312, 0), (156, 90)][n as usize % 4];
        let (from, to) = (corner(line), corner(line + 1));
        let between = |from: i32, to: i32| from + (f64::from(to - from) * along) as i32;

        let y = match self.pattern {
            6 => 705 + between(from.1, to.1),
            7 => {
                if line < 4 {
                    712
                } else {
                    1100
                }
            }
            5 => isometric_y + ([240.0, 120.0, -120.0][line as usize % 3] * along) as i32,
            4 => 705 + 470 * (line % 2),
            _ => 705 + (470.0 * along) as i32,
        };

        let x = match self.pattern {
            // The middle of the stroke counts. Each line jumps a little earlier than the one
            // before.
            1 => 182 + 119 * line + jump,
            2 => 170 + 295 * (line / 4) + [0, 71 + jump, 59, 177][line as usize % 4],
            3 => 170 + 59 * line + (354.0 * along) as i32,
            4 => 170 + 59 * (line / 2),
            6 => left + 4 + between(from.0, to.0),
            7 => 208 + 416 * line.min(3) + 165,
            5 => 52 * column + 4 + ([0.0, 208.0, 208.0][line as usize % 3] * along) as i32,
            _ => 170 + 59 * line,
        };

        samples.push(Sample {
            x: WIDTH - 1 - x,
            y: HEIGHT - 1 - y,
            is_touching: part < stroke_time,
            time: now(),
            ..Sample::default()
        });

        true
    }
}

/**************************************************************************************************/

fn property() -> String {
    let mut value = [0; 92];

    unsafe {
        __system_property_get(PROPERTY.as_ptr(), value.as_mut_ptr());
        CStr::from_ptr(value.as_ptr()).to_string_lossy().into_owned()
    }
}

/**************************************************************************************************/
