use std::{
    io::Result,
    mem::{replace, take},
    sync::Arc,
    time::Duration,
};

use supernote_ink::{HEIGHT, Layer, Rect, Refresher, WIDTH, now};

use crate::preview::{Pixels, Settling};

/**************************************************************************************************/

/// Erased pixels, with what the page has there.
type Erased = Vec<(i32, i32, u8)>;

/**************************************************************************************************/

/// How often to look for lines on the page.
const SEARCH_INTERVAL: Duration = Duration::from_millis(10);

/// For how long to repaint what was drawn or erased whenever the ink is emptied, which stops the panel, though the
/// driver takes it for done. Repainting takes 0.2 s, or twice that if the panel was busy, and the ink may be
/// emptied every 0.3 s: with less than that, some of it never got done.
const REPAINT_TIME: Duration = Duration::from_millis(650);

/// How long after the ink was emptied the panel stops: the memory changes some milliseconds before. What is
/// sent again too early stops as well.
const STOP_TIME: Duration = Duration::from_millis(15);

/// How many pixels of a line to look at.
const PROBES: usize = 16;

/// In place of a pixel of the page that is not covered.
const NOT_COVERED: u8 = u8::MAX;

/**************************************************************************************************/

/// What is drawn over the page: the stroke, and lines that the note app may not show yet. Keeps them there while
/// the note app empties the ink, as `CLAUDE.md` describes.
pub struct Overlay {
    layer: Arc<Layer>,
    refresher: Refresher,

    /// What the ink has of the stroke or mark.
    drawn: Pixels,

    /// Lines that the note app may not show yet.
    settling: Vec<Settling>,

    /// When the page was last searched for them.
    searched: Duration,

    /// What the panel may still be darkening, and since when.
    fresh: Vec<(Duration, Pixels)>,

    /// What was erased lately, and when. The panel may still be lightening it.
    gone: Vec<(Duration, Erased)>,

    /// When the ink was emptied, until `redo` deals with that.
    wiped: Option<Duration>,

    /// What the page had where it is covered, for each pixel of the panel.
    covered: Vec<u8>,
}

impl Overlay {
    pub fn open() -> Result<Self> {
        let layer = Arc::new(Layer::open()?);

        Ok(Self {
            refresher: Refresher::new(layer.clone()),
            layer,
            drawn: Pixels::new(),
            settling: Vec::new(),
            searched: Duration::ZERO,
            fresh: Vec::new(),
            gone: Vec::new(),
            wiped: None,
            covered: vec![NOT_COVERED; (WIDTH * HEIGHT) as usize],
        })
    }

    /// Whether there is nothing to look after.
    pub fn is_idle(&self) -> bool {
        self.drawn.is_empty() && self.settling.is_empty() && self.gone.is_empty()
    }

    /// Changes the stroke. Only touches pixels that differ, as the display takes longer for larger areas.
    pub fn show(&mut self, wanted: Pixels) {
        let before = replace(&mut self.drawn, wanted);
        let erased = self.erase(&before);

        let mut added = self.drawn.clone();
        added.retain(|pixel| before.binary_search(pixel).is_err());

        for &(x, y) in &added {
            self.layer.fill(x, y);
            self.cover(x, y);
        }

        // Otherwise they would be erased once more after the line has settled.
        for (_, pixels) in &mut self.gone {
            pixels.retain(|&(x, y, _)| added.binary_search(&(x, y)).is_err());
        }

        let area = bounds(erased.iter().chain(&added));
        let time = now();
        self.fresh.retain(|(since, _)| is_recent(*since, time));
        self.fresh.push((time, added));
        self.refresh(area, erased);
    }

    /// Keeps the stroke until the page has it as a line, for which `update` has to be told of the number.
    pub fn keep(&mut self, id: i32) {
        self.settling.push(Settling::new(id, take(&mut self.drawn)));
    }

    /// Has to be called all the time. Takes the numbers of lines, and whether they were added or given up.
    pub fn update(&mut self, added: &[(i32, bool)]) {
        self.settle(added);
        self.repair();
        self.watch();
    }
}

/**************************************************************************************************/

// The steps of `update`.
impl Overlay {
    /// Lets go of lines that the page has by now, or that nobody adds.
    fn settle(&mut self, added: &[(i32, bool)]) {
        let time = now();

        for &(id, is_added) in added {
            if let Some(line) = self.settling.iter_mut().find(|line| line.id == id) {
                line.resolve(is_added, time);
            }
        }

        if time.saturating_sub(self.searched) >= SEARCH_INTERVAL {
            self.searched = time;
            let is_dark = |x, y| self.layer.is_page_dark(x, y) && !self.layer.is_covered(x, y);
            self.settling.iter_mut().for_each(|line| line.search(is_dark, time));
        }

        while let Some(at) = self.settling.iter().position(|line| line.is_over(time)) {
            let line = self.settling.remove(at);

            if line.is_settled(time) {
                // What is there now is the line itself.
                line.pixels.iter().for_each(|&(x, y)| self.covered[index(x, y)] = NOT_COVERED);
            }

            let mut erased = self.erase(&line.pixels);

            // The panel has what is dark on the page already.
            erased.retain(|&(x, y)| {
                let is_dark = self.layer.is_page_dark(x, y);

                if is_dark {
                    self.layer.empty(x, y);
                }

                !is_dark
            });

            self.refresh(bounds(&erased), erased);
        }
    }

    /// The note app empties the whole layer after it adds a line. Others may still be on their way then, or
    /// being drawn. This has to be fast, see `REPAIR_INTERVAL`.
    fn repair(&mut self) {
        let has = |is_there: &dyn Fn(i32, i32) -> bool| {
            self.lines().all(|line| probes(line).all(|(x, y)| is_there(x, y)))
        };

        let mut is_wiped = !has(&|x, y| self.layer.is_black(x, y));
        // The page may also have been drawn anew without them.
        let is_page_new = !has(&|x, y| self.layer.is_page_dark(x, y));

        if !is_wiped && !is_page_new {
            if self.wiped.take_if(|wiped| now().saturating_sub(*wiped) >= STOP_TIME).is_some() {
                self.redo();
            }

            return;
        }

        // First of all, as the panel may turn them white otherwise. The newest are at the end.
        for &(x, y) in self.lines().rev().flatten() {
            // It often happens right after the page was drawn anew, so while this runs.
            is_wiped |= self.layer.fill(x, y);
        }

        let pixels: Pixels = self.lines().flatten().copied().collect();

        for &(x, y) in &pixels {
            is_wiped |= self.layer.fill(x, y);
            self.cover(x, y);
        }

        // Usually the panel still has them. Large areas would only keep it from showing new pixels.
        let area = bounds(pixels.iter().filter(|&&(x, y)| !self.layer.is_shown(x, y)));
        self.refresh(area, Pixels::new());

        if is_wiped {
            self.wiped = Some(now());
        }
    }

    /// Repaints what the panel was repainting when the ink was emptied: without that, lines miss parts or are gray,
    /// and erased ones stay on the screen, though no memory has them.
    fn redo(&mut self) {
        let time = now();
        // They keep their times, or it would never end.
        self.fresh.retain(|(since, _)| is_recent(*since, time));
        let mut pixels: Pixels =
            self.fresh.iter().flat_map(|(_, pixels)| pixels).copied().collect();

        // The panel may have dropped any part of a line, such as in a note that was just opened.
        for line in &mut self.settling {
            line.paint(time);
            pixels.extend(&line.pixels);
        }

        pixels.sort_unstable();
        pixels.dedup();
        // Some may be erased since.
        pixels.retain(|&(x, y)| self.is_used(x, y));
        pixels.iter().for_each(|&(x, y)| self.layer.redo(x, y));

        self.refresh(bounds(&pixels), Pixels::new());
        self.gone.retain(|(since, _)| is_recent(*since, time));
        self.lighten(self.gone.iter().flat_map(|(_, pixels)| pixels).copied().collect());
    }

    /// Keeps the page light where something was erased: the display may just have merged that into it.
    fn watch(&mut self) {
        let time = now();
        self.gone.retain(|(since, _)| is_recent(*since, time));
        let mut merged = Erased::new();

        for (_, pixels) in &mut self.gone {
            merged.extend(pixels.extract_if(.., |(x, y, _)| self.layer.is_page_dark(*x, *y)));
        }

        if !merged.is_empty() {
            self.lighten(merged.clone());
            self.gone.push((time, merged));
        }
    }
}

/**************************************************************************************************/

// What the steps have in common.
impl Overlay {
    /// The pixels of all lines and of the stroke, which is last.
    fn lines(&self) -> impl DoubleEndedIterator<Item = &Pixels> {
        self.settling.iter().map(|line| &line.pixels).chain([&self.drawn])
    }

    /// Whether the stroke or any line has a pixel.
    fn is_used(&self, x: i32, y: i32) -> bool {
        self.lines().any(|line| line.binary_search(&(x, y)).is_ok())
    }

    /// Darkens the page as well, in case the ink is emptied.
    fn cover(&mut self, x: i32, y: i32) {
        if let Some(old) = self.layer.cover(x, y) {
            self.covered[index(x, y)] = old;
        }
    }

    /// Erases what neither the stroke nor any line has, and returns that. Has to be refreshed.
    fn erase(&mut self, pixels: &[(i32, i32)]) -> Pixels {
        let erased: Pixels = pixels.iter().copied().filter(|&(x, y)| !self.is_used(x, y)).collect();
        let mut gone = Erased::new();

        for &(x, y) in &erased {
            let old = replace(&mut self.covered[index(x, y)], NOT_COVERED);

            // Before erasing, which looks at the page.
            if old != NOT_COVERED {
                self.layer.uncover(x, y, old);
            }

            self.layer.erase(x, y);
            gone.extend(self.layer.light(x, y).map(|old| (x, y, old)));
        }

        if !gone.is_empty() {
            self.gone.push((now(), gone));
        }

        erased
    }

    /// Repaints erased pixels.
    fn lighten(&self, mut pixels: Erased) {
        pixels.retain(|&(x, y, _)| !self.is_used(x, y));

        for &(x, y, old) in &pixels {
            self.layer.uncover(x, y, old);
            self.layer.erase(x, y);
            self.layer.redo(x, y);
        }

        let erased: Pixels = pixels.iter().map(|&(x, y, _)| (x, y)).collect();
        self.refresh(bounds(&erased), erased);
    }

    /// Has the panel show an area. It takes what was erased apart, as that needs more time.
    fn refresh(&self, area: Option<Rect>, erased: Pixels) {
        if let Some(area) = area {
            self.refresher.push(area, erased);
        }
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        for line in take(&mut self.settling) {
            let erased = self.erase(&line.pixels);
            self.refresh(bounds(&erased), erased);
        }

        self.show(Pixels::new());
    }
}

/**************************************************************************************************/

/// The area around some pixels.
fn bounds<'a>(pixels: impl IntoIterator<Item = &'a (i32, i32)>) -> Option<Rect> {
    pixels
        .into_iter()
        .filter_map(|&(x, y)| Rect::new(x, y, x, y))
        .reduce(Rect::join)
}

fn index(x: i32, y: i32) -> usize { (y * WIDTH + x) as usize }

/// Whether something was drawn or erased so lately that it has to be repainted.
fn is_recent(since: Duration, time: Duration) -> bool { time.saturating_sub(since) < REPAINT_TIME }

/// Some of the pixels, spread over all of them.
fn probes(pixels: &Pixels) -> impl Iterator<Item = (i32, i32)> {
    pixels.iter().copied().step_by((pixels.len() / PROBES).max(1))
}

/**************************************************************************************************/
