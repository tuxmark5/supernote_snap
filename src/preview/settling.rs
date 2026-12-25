use std::time::Duration;

use supernote_ink::{Layer, now};

use crate::preview::Pixels;

/**************************************************************************************************/

/// How long the page has to have a line for it to stay. Before, the ink gets there for up to 230 ms and goes
/// again, as the display merges the two when the note app empties the ink.
const SETTLE_TIME: Duration = Duration::from_millis(350);

/// How long the panel has to be left alone after it was asked to paint a line. If the ink is emptied before, parts of
/// it may be missing for good, so they are painted again.
const PAINT_TIME: Duration = Duration::from_millis(400);

/// When to let go of a line regardless of that, after it was drawn: whoever draws three lines per second never
/// leaves the panel alone. Until then it was painted about four times.
const PAINT_LIMIT: Duration = Duration::from_millis(1300);

/// How long to wait for that after a line was added. Gray ones are not recognized on the page.
const ARRIVAL_TIME: Duration = Duration::from_millis(2500);

/// How long to wait for a line to be added, in case nobody tells.
const ADD_TIME: Duration = Duration::from_secs(20);

/**************************************************************************************************/

/// A line that is finished, but may not be on the page yet.
pub struct Settling {
    pub id: i32,
    pub pixels: Pixels,

    /// When to give up on it.
    until: Duration,

    is_added: bool,

    /// Since when the page has it.
    found: Option<Duration>,

    drawn: Duration,

    /// When the panel was last asked to paint it.
    painted: Duration,
}

impl Settling {
    pub fn new(id: i32, pixels: Pixels) -> Self {
        let time = now();

        Self {
            id,
            pixels,
            until: time + ADD_TIME,
            is_added: false,
            found: None,
            drawn: time,
            painted: time,
        }
    }

    /// Tells that the note app has it now, or that it will not get it.
    pub fn resolve(&mut self, is_added: bool, time: Duration) {
        self.is_added = is_added;
        self.until = if is_added { time + ARRIVAL_TIME } else { time };
    }

    /// Tells that the panel was asked to paint it.
    pub fn paint(&mut self, time: Duration) { self.painted = time; }

    /// Looks whether the page has it, given which of its pixels are dark there.
    pub fn search(&mut self, is_dark: impl Fn(i32, i32) -> bool, time: Duration) {
        let is_found = self.is_added && self.is_found(is_dark);
        self.found = is_found.then(|| self.found.unwrap_or(time));
    }

    pub fn is_over(&self, time: Duration) -> bool { self.is_settled(time) || self.until <= time }

    pub fn is_settled(&self, time: Duration) -> bool {
        let is_painted = time.saturating_sub(self.painted) >= PAINT_TIME
            || time.saturating_sub(self.drawn) >= PAINT_LIMIT;

        is_painted && self.found.is_some_and(|found| time.saturating_sub(found) >= SETTLE_TIME)
    }

    /// The grid alone may cover some of it, and the edges may differ a little.
    fn is_found(&self, is_dark: impl Fn(i32, i32) -> bool) -> bool {
        let marks = self.pixels.iter().copied().filter(|&(x, y)| Layer::is_mark(x, y));
        let (dark, light): (Vec<_>, Vec<_>) = marks.partition(|&(x, y)| is_dark(x, y));
        dark.len() > 2 * light.len()
    }
}

/**************************************************************************************************/

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_lines_on_the_page_but_not_the_grid() {
        let pixels = (227..700).flat_map(|x| (287..291).map(move |y| (x, y))).collect();
        let line = Settling::new(1, pixels);
        assert!(line.is_found(|x, y| line.pixels.contains(&(x, y))));
        assert!(!line.is_found(|_, _| false));
        // The grid is a pixel wide, this line 4.
        assert!(!line.is_found(|_, y| y == 288));
    }

    #[test]
    fn settles_once_the_page_has_it_for_long_enough() {
        let mut line = Settling::new(1, vec![(0, 0), (8, 0), (16, 0)]);
        let begin = line.drawn;
        let after = |millis| begin + Duration::from_millis(millis);

        line.search(|_, _| true, after(100));
        assert!(!line.is_over(after(5000)), "it was not added yet");

        line.resolve(true, after(200));
        line.search(|_, _| true, after(200));
        assert!(!line.is_over(after(500)));
        assert!(line.is_settled(after(600)));

        // The panel has to paint it again, but not forever.
        line.paint(after(500));
        assert!(!line.is_settled(after(600)));
        line.paint(after(1200));
        assert!(line.is_settled(after(1300)));

        // It has gone from the page.
        line.search(|_, _| false, after(1300));
        assert!(!line.is_over(after(1300)) && line.is_over(after(2700)));
    }

    #[test]
    fn gives_up_on_lines_that_were_not_added() {
        let mut line = Settling::new(1, vec![(0, 0)]);
        let time = line.drawn;
        line.resolve(false, time);
        assert!(line.is_over(time) && !line.is_settled(time));
    }
}

/**************************************************************************************************/
