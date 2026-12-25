//! Draws lines without a pen, to test a build with the feature `replay` on the tablet: snapping has to be on
//! and the note open upright on its left side. `setprop debug.linesnap.replay ID:LINES:MILLISECONDS`
//! starts it, with the time from one line to the next.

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
}

/**************************************************************************************************/

impl Replay {
    pub fn new() -> Self { Self { started: property(), ..Self::default() } }

    /// Takes the place of the pen while it lasts. Returns whether it does.
    pub fn read(&mut self, samples: &mut Vec<Sample>) -> bool {
        let property = property();

        if property != self.started {
            let mut numbers = property.split(':').skip(1).map_while(|n| n.parse::<u32>().ok());
            self.lines = numbers.next().unwrap_or(0);
            self.line_time = Duration::from_millis(numbers.next().unwrap_or(320).max(20).into());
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
        let (x, y) = (170 + 59 * line as i32, 705 + (470.0 * along) as i32);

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
