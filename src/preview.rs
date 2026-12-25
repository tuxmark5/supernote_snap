//! Follows the pen and shows the line that a stroke would become in the ink layer of the display.

use std::{
    io::Result,
    mem::take,
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use supernote_ink::{HEIGHT, Layer, Pen, Rect, Refresher, Sample, WIDTH, now};

use crate::{Grid, Point, Style, bars, connect, is_tap, snap, snap_point};

/**************************************************************************************************/

/// The width of the toolbar at a side of the screen, in pixels.
const TOOLBAR: f64 = 100.0;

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

/// How often to look whether the ink was emptied. A line that was missing for 34 ms was turned white and black
/// again by the panel, which left it gray; 14 ms did no harm.
const REPAIR_INTERVAL: Duration = Duration::from_millis(2);

/// How often to look for lines on the page.
const SETTLE_INTERVAL: Duration = Duration::from_millis(10);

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

/// How often to report a pen that stays above the screen.
const NEAR_INTERVAL: Duration = Duration::from_millis(200);

/// How often to report a pen that just touched the screen, and for how long. The first time after the note was
/// opened or came back, the note app answers that by allowing it to write, some 20 ms later.
const TOUCH_INTERVAL: Duration = Duration::from_millis(20);
const TOUCH_TIME: Duration = Duration::from_millis(300);

/// How long the first point of a line waits for the second.
const MARK_TIME: Duration = Duration::from_secs(10);

/// The least size of the dot at that point, and by how much it is wider than a line; in pixels.
const MARK_RADIUS: f64 = 7.0;
const MARK_MARGIN: f64 = 3.0;

/// How often to look at the settings while the pen is away.
const TIMEOUT: Duration = Duration::from_millis(50);

/**************************************************************************************************/

static CONTROL: Mutex<Control> = Mutex::new(Control { session: 0, settings: None });
static CHANGED: Condvar = Condvar::new();

/// Lines by their numbers, and whether they were added or given up.
static ADDED: Mutex<Vec<(i32, bool)>> = Mutex::new(Vec::new());

static FOLLOWER: Mutex<Option<Follower>> = Mutex::new(None);

/**************************************************************************************************/

/// Pixels of the panel, sorted.
type Pixels = Vec<(i32, i32)>;

/// Erased pixels, with what the page has there.
type Erased = Vec<(i32, i32, u8)>;

/**************************************************************************************************/

#[derive(Clone, Debug)]
pub enum Event {
    Line(Finished),

    /// The pen is about to touch the screen or just did, so the note app has to be kept from writing: it allows that
    /// again by itself, such as after a change of pens or pages.
    Near,
}

/**************************************************************************************************/

/// A line of the page that is finished.
#[derive(Clone, Debug)]
pub struct Finished {
    /// For `added`.
    pub id: i32,

    pub line: [Point; 2],

    /// From when the pen reported something until the change was in the ink layer.
    pub delays: Vec<Duration>,
}

/**************************************************************************************************/

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    pub divisions: u32,

    /// Whether lines may go in any direction.
    pub is_free: bool,

    /// Whether taps on two points make a line, too.
    pub is_tapping: bool,

    pub style: Style,

    /// In the units of the note.
    pub thickness: f64,

    /// By how many quarters the display is turned.
    pub rotation: u32,

    pub is_toolbar_right: bool,

    /// Something else is open that takes the pen.
    pub is_busy: bool,
}

/**************************************************************************************************/

struct Control {
    /// Goes up with each start of the plugin, which may happen within one process.
    session: i32,

    /// `None` while the pen is free to write.
    settings: Option<Options>,
}

/**************************************************************************************************/

/// Has the devices open, so it only exists while lines are drawn.
struct Follower {
    layer: Arc<Layer>,
    refresher: Refresher,
    pen: Pen,
    #[cfg(all(feature = "replay", target_os = "android"))]
    replay: crate::replay::Replay,
    stroke: Option<Stroke>,

    /// The first point of a line that waits for the second.
    mark: Option<Mark>,

    /// When the pen was last reported to be near.
    near: Duration,

    /// Lines that the note app may not show yet.
    settling: Vec<Settling>,

    /// How many lines there were.
    count: i32,

    /// When the page was last searched for them.
    searched: Duration,

    /// What the ink has of the stroke or mark.
    drawn: Pixels,

    /// What the panel may still be darkening, and since when.
    fresh: Vec<(Duration, Pixels)>,

    /// When the ink was emptied, until `redo` deals with that.
    wiped: Option<Duration>,

    /// What was erased lately, and when. The panel may still be lightening it.
    gone: Vec<(Duration, Erased)>,

    /// What the page had where it is covered, for each pixel of the panel.
    covered: Vec<u8>,
}

/**************************************************************************************************/

impl Follower {
    fn open() -> Result<Self> {
        let layer = Arc::new(Layer::open()?);

        Ok(Self {
            refresher: Refresher::new(layer.clone()),
            layer,
            pen: Pen::open()?,
            #[cfg(all(feature = "replay", target_os = "android"))]
            replay: crate::replay::Replay::new(),
            stroke: None,
            mark: None,
            near: Duration::ZERO,
            settling: Vec::new(),
            count: 0,
            searched: Duration::ZERO,
            drawn: Pixels::new(),
            fresh: Vec::new(),
            wiped: None,
            gone: Vec::new(),
            covered: vec![NOT_COVERED; (WIDTH * HEIGHT) as usize],
        })
    }

    /// Waits a moment for the pen.
    fn step(&mut self, options: Options) -> Result<Option<Event>> {
        let mut samples = Vec::new();
        let is_idle = self.drawn.is_empty() && self.settling.is_empty() && self.gone.is_empty();
        let timeout = if is_idle { TIMEOUT } else { REPAIR_INTERVAL };

        #[cfg(all(feature = "replay", target_os = "android"))]
        let is_replaying = self.replay.read(&mut samples);
        #[cfg(not(all(feature = "replay", target_os = "android")))]
        let is_replaying = false;

        if !is_replaying {
            self.pen.read(timeout, &mut samples)?;
        }

        let mut finished = None;

        for sample in &samples {
            if sample.is_touching {
                let stroke = self
                    .stroke
                    .get_or_insert_with(|| Stroke::new(sample, options, self.mark.take()));
                stroke.end = to_screen(sample.x, sample.y, stroke.rotation);
            } else if let Some(stroke) = self.stroke.take() {
                finished = self.finish(stroke, options);
            }
        }

        // It would stay forever if the user has changed their mind, or turned the page.
        if self.mark.take_if(|mark| !mark.is_wanted(options)).is_some() {
            self.show(Pixels::new());
        }

        self.settle();
        self.repair();
        self.watch();
        let is_changed = self.stroke.as_mut().is_some_and(|stroke| stroke.update(options));

        if is_changed && let Some(stroke) = &self.stroke {
            self.show(stroke.pixels.clone());
        }

        if let (true, Some(stroke), Some(sample)) = (is_changed, &mut self.stroke, samples.last()) {
            stroke.delays.push(now().saturating_sub(sample.time));
        }

        if let Some(finished) = finished {
            return Ok(Some(Event::Line(finished)));
        }

        let is_above = samples.last().is_some_and(|sample| !sample.is_touching);
        let is_new = self.stroke.as_ref().is_some_and(|stroke| {
            stroke.is_allowed && now().saturating_sub(stroke.begin) < TOUCH_TIME
        });
        let interval = if is_new {
            TOUCH_INTERVAL
        } else {
            NEAR_INTERVAL
        };
        let is_near = (is_above || is_new) && now().saturating_sub(self.near) >= interval;

        if is_near {
            self.near = now();
        }

        Ok(is_near.then_some(Event::Near))
    }

    fn finish(&mut self, mut stroke: Stroke, options: Options) -> Option<Finished> {
        stroke.update(options);
        self.mark = stroke.mark();

        if stroke.line.is_none() && self.mark.is_none() {
            stroke.pixels.clear();
        }

        self.show(stroke.pixels);
        let line = stroke.line?;
        self.count = self.count.wrapping_add(1);
        self.settling.push(Settling::new(self.count, take(&mut self.drawn)));

        Some(Finished {
            id: self.count,
            line,
            delays: stroke.delays,
        })
    }

    /// Lets go of lines that the page has by now, or that nobody adds.
    fn settle(&mut self) {
        let time = now();

        for (id, is_added) in take(&mut *added_lines()) {
            if let Some(line) = self.settling.iter_mut().find(|line| line.id == id) {
                line.is_added = is_added;
                line.until = if is_added { time + ARRIVAL_TIME } else { time };
            }
        }

        if time.saturating_sub(self.searched) >= SETTLE_INTERVAL {
            self.searched = time;
            let is_dark = |x, y| self.layer.is_page_dark(x, y) && !self.layer.is_covered(x, y);

            for line in &mut self.settling {
                let is_found = line.is_added && line.is_found(is_dark);
                line.found = is_found.then(|| line.found.unwrap_or(time));
            }
        }

        while let Some(at) = self.settling.iter().position(|line| line.is_over(time)) {
            let line = self.settling.remove(at);

            if line.is_settled(time) {
                // What is there now is the line itself.
                line.pixels.iter().for_each(|&(x, y)| self.covered[index(x, y)] = NOT_COVERED);
            }

            // The panel has what is dark on the page already.
            let (_, mut erased) = self.erase(&line.pixels);

            erased.retain(|&(x, y)| {
                let is_dark = self.layer.is_page_dark(x, y);

                if is_dark {
                    self.layer.empty(x, y);
                }

                !is_dark
            });

            self.refresh((erased.iter().copied().fold(None, join), erased));
        }
    }

    /// The pixels of all lines and of the stroke.
    fn lines(&self) -> impl Iterator<Item = &Pixels> {
        self.settling.iter().map(|line| &line.pixels).chain([&self.drawn])
    }

    /// The note app empties the whole layer after it adds a line. Others may still be on their way then, or
    /// being drawn. This has to be fast, see `REPAIR_INTERVAL`.
    fn repair(&mut self) {
        let layer = self.layer.clone();
        let is_missing = |x, y| !layer.is_black(x, y);
        let mut is_wiped = self.lines().any(|line| probes(line).any(|(x, y)| is_missing(x, y)));
        // The page may also have been drawn anew without them.
        let is_page_new = self
            .lines()
            .any(|line| probes(line).any(|(x, y)| !self.layer.is_page_dark(x, y)));

        if !is_wiped && !is_page_new {
            if self.wiped.take_if(|wiped| now().saturating_sub(*wiped) >= STOP_TIME).is_some() {
                self.redo();
            }

            return;
        }

        let mut area = None;
        // Not `lines`, which borrows all of it.
        let lines = self.settling.iter().map(|line| &line.pixels).chain([&self.drawn]);

        // First of all, as the panel may turn them white otherwise. The newest are at the end.
        for &(x, y) in lines.clone().rev().flatten() {
            // It often happens right after the page was drawn anew, so while this runs.
            is_wiped |= self.layer.fill(x, y);
        }

        for &(x, y) in lines.flatten() {
            is_wiped |= self.layer.fill(x, y);
            cover(&self.layer, &mut self.covered, x, y);

            // Usually the panel still has them. Large areas would only keep it from showing new pixels.
            if !self.layer.is_shown(x, y) {
                area = join(area, (x, y));
            }
        }

        self.refresh((area, Pixels::new()));

        if is_wiped {
            self.wiped = Some(now());
        }
    }

    /// Repaints what the panel was repainting when the ink was emptied: without that, lines miss parts or are gray,
    /// and erased ones stay on the screen, though no memory has them.
    fn redo(&mut self) {
        let time = now();
        let is_recent = |since: &Duration| time.saturating_sub(*since) < REPAINT_TIME;
        // They keep their times, or it would never end.
        self.fresh.retain(|(since, _)| is_recent(since));
        let mut pixels: Pixels =
            self.fresh.iter().flat_map(|(_, pixels)| pixels).copied().collect();

        // The panel may have dropped any part of a line, such as in a note that was just opened.
        for line in &mut self.settling {
            line.painted = time;
            pixels.extend(&line.pixels);
        }

        pixels.sort_unstable();
        pixels.dedup();
        // Some may be erased since.
        pixels.retain(|&(x, y)| !self.is_free(x, y));

        for &(x, y) in &pixels {
            self.layer.redo(x, y);
        }

        self.refresh((pixels.iter().copied().fold(None, join), Pixels::new()));
        self.gone.retain(|(since, _)| is_recent(since));
        self.lighten(self.gone.iter().flat_map(|(_, pixels)| pixels).copied().collect());
    }

    /// Keeps the page light where something was erased: the display may just have merged that into it.
    fn watch(&mut self) {
        let time = now();
        self.gone.retain(|(since, _)| time.saturating_sub(*since) < REPAINT_TIME);
        let mut merged = Erased::new();

        for (_, pixels) in &mut self.gone {
            merged.extend(pixels.extract_if(.., |(x, y, _)| self.layer.is_page_dark(*x, *y)));
        }

        if !merged.is_empty() {
            self.lighten(merged.clone());
            self.gone.push((time, merged));
        }
    }

    /// Repaints erased pixels.
    fn lighten(&self, mut pixels: Erased) {
        pixels.retain(|&(x, y, _)| self.is_free(x, y));

        if pixels.is_empty() {
            return;
        }

        for &(x, y, old) in &pixels {
            self.layer.uncover(x, y, old);
            self.layer.erase(x, y);
            self.layer.redo(x, y);
        }

        let erased: Pixels = pixels.iter().map(|&(x, y, _)| (x, y)).collect();
        self.refresh((erased.iter().copied().fold(None, join), erased));
    }

    /// Whether neither the stroke nor any line has a pixel.
    fn is_free(&self, x: i32, y: i32) -> bool {
        self.lines().all(|line| line.binary_search(&(x, y)).is_err())
    }

    /// Changes the stroke. Only touches pixels that differ, as the display takes longer for larger areas.
    fn show(&mut self, wanted: Pixels) {
        let before = std::mem::replace(&mut self.drawn, wanted);
        let (mut area, erased) = self.erase(&before);

        let mut added = self.drawn.clone();
        added.retain(|pixel| before.binary_search(pixel).is_err());

        for &(x, y) in &added {
            self.layer.fill(x, y);
            cover(&self.layer, &mut self.covered, x, y);
            area = join(area, (x, y));
        }

        // Otherwise they would be erased once more after the line has settled.
        for (_, pixels) in &mut self.gone {
            pixels.retain(|&(x, y, _)| added.binary_search(&(x, y)).is_err());
        }

        let time = now();
        self.fresh.retain(|(since, _)| time.saturating_sub(*since) < REPAINT_TIME);
        self.fresh.push((time, added));

        self.refresh((area, erased));
    }

    /// Erases what neither the stroke nor any line has. Returns what to refresh.
    fn erase(&mut self, pixels: &[(i32, i32)]) -> (Option<Rect>, Pixels) {
        let erased: Pixels = pixels.iter().copied().filter(|&(x, y)| self.is_free(x, y)).collect();
        let mut gone = Erased::new();

        for &(x, y) in &erased {
            let old = std::mem::replace(&mut self.covered[index(x, y)], NOT_COVERED);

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

        (erased.iter().copied().fold(None, join), erased)
    }

    fn refresh(&self, (area, erased): (Option<Rect>, Pixels)) {
        if let Some(area) = area {
            self.refresher.push(area, erased);
        }
    }
}

impl Drop for Follower {
    fn drop(&mut self) {
        for line in take(&mut self.settling) {
            let area = self.erase(&line.pixels);
            self.refresh(area);
        }

        self.show(Pixels::new());
    }
}

/**************************************************************************************************/

/// A line that is finished, but may not be on the page yet.
struct Settling {
    id: i32,
    pixels: Pixels,
    until: Duration,
    is_added: bool,

    /// Since when the page has it.
    found: Option<Duration>,

    drawn: Duration,

    /// When the panel was last asked to paint it.
    painted: Duration,
}

/**************************************************************************************************/

impl Settling {
    fn new(id: i32, pixels: Pixels) -> Self {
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

    fn is_settled(&self, time: Duration) -> bool {
        let is_painted = time.saturating_sub(self.painted) >= PAINT_TIME
            || time.saturating_sub(self.drawn) >= PAINT_LIMIT;

        is_painted && self.found.is_some_and(|found| time.saturating_sub(found) >= SETTLE_TIME)
    }

    fn is_over(&self, time: Duration) -> bool { self.is_settled(time) || self.until <= time }

    /// The grid alone may cover some of it, and the edges may differ a little.
    fn is_found(&self, is_dark: impl Fn(i32, i32) -> bool) -> bool {
        let marks = self.pixels.iter().copied().filter(|&(x, y)| Layer::is_mark(x, y));
        let (dark, light): (Vec<_>, Vec<_>) = marks.partition(|&(x, y)| is_dark(x, y));
        dark.len() > 2 * light.len()
    }
}

/**************************************************************************************************/

/// A point of the grid that was tapped.
#[derive(Clone, Copy, Debug)]
struct Mark {
    /// On the screen.
    point: Point,

    rotation: u32,
    begin: Duration,
}

impl Mark {
    fn is_wanted(&self, options: Options) -> bool {
        options.is_tapping
            && !options.is_busy
            && options.rotation == self.rotation
            && now().saturating_sub(self.begin) < MARK_TIME
    }
}

/**************************************************************************************************/

struct Stroke {
    rotation: u32,
    begin: Duration,

    /// Whether it began where lines may be drawn.
    is_allowed: bool,

    /// On the screen.
    start: Point,
    end: Point,

    /// Where the line begins if that was tapped before.
    from: Option<Point>,

    line: Option<[Point; 2]>,

    /// Where to show a dot instead of a line.
    dot: Option<Point>,

    /// What `pixels` were made for.
    shape: Option<([Point; 2], Options)>,

    pixels: Pixels,
    delays: Vec<Duration>,
}

/**************************************************************************************************/

impl Stroke {
    fn new(sample: &Sample, options: Options, mark: Option<Mark>) -> Self {
        let start = to_screen(sample.x, sample.y, options.rotation);
        let (width, _) = screen(options.rotation);

        let is_on_toolbar = if options.is_toolbar_right {
            start.x > f64::from(width) - TOOLBAR
        } else {
            start.x < TOOLBAR
        };

        Self {
            rotation: options.rotation,
            begin: now(),
            is_allowed: !is_on_toolbar && !options.is_busy && !sample.is_eraser,
            start,
            end: start,
            from: mark.filter(|mark| mark.is_wanted(options)).map(|mark| mark.point),
            line: None,
            dot: None,
            shape: None,
            pixels: Pixels::new(),
            delays: Vec::new(),
        }
    }

    /// Snaps it again. Returns whether it looks different.
    fn update(&mut self, options: Options) -> bool {
        let (width, height) = screen(self.rotation);
        let grid = Grid::new(width, height, options.divisions).filter(|_| self.is_allowed);
        (self.line, self.dot) = (None, None);

        if let Some(grid) = grid {
            self.line = match self.from {
                Some(from) => connect(from, self.end, &grid, options.is_free),
                None => snap(self.start, self.end, &grid, options.is_free),
            };

            let is_tap = options.is_tapping && is_tap(self.start, self.end, &grid);
            let start = is_tap.then(|| snap_point(self.start, &grid));
            self.dot = self.from.or(start).filter(|_| self.line.is_none());
        }

        // A dot is a line without length.
        let shape = self.line.or(self.dot.map(|dot| [dot; 2])).map(|line| (line, options));

        if shape == self.shape {
            return false;
        }

        self.pixels = shape.map_or_else(Pixels::new, |(line, _)| {
            let pixels: Pixels = if self.dot.is_some() {
                dot(line[0], options.thickness).collect()
            } else {
                pixels(line, options.style, options.thickness).collect()
            };

            let mut pixels: Pixels =
                pixels.into_iter().map(|(x, y)| to_panel(x, y, self.rotation)).collect();
            pixels.retain(|(x, y)| (0..WIDTH).contains(x) && (0..HEIGHT).contains(y));
            pixels.sort_unstable();
            pixels.dedup();
            pixels
        });

        self.shape = shape;
        true
    }

    /// The point that waits for another one once the pen is lifted. A second tap on it takes it back.
    fn mark(&self) -> Option<Mark> {
        let point = self.dot.filter(|_| self.from.is_none())?;
        Some(Mark {
            point,
            rotation: self.rotation,
            begin: now(),
        })
    }
}

/**************************************************************************************************/

/// Starts anew; whatever an earlier session still waits for ends.
pub fn start() -> i32 {
    let mut control = control();
    control.session += 1;
    control.settings = None;
    CHANGED.notify_all();
    control.session
}

pub fn stop(session: i32) {
    let mut control = control();

    if control.session == session {
        control.session += 1;
        control.settings = None;
        CHANGED.notify_all();
    }
}

/// Lets the pen draw lines, or not with `None`.
pub fn set(session: i32, settings: Option<Options>) {
    let mut control = control();

    if control.session == session {
        control.settings = settings;
        CHANGED.notify_all();
    }
}

/// Tells that the note app has a line now, or that it will not get it.
pub fn added(id: i32, is_added: bool) { added_lines().push((id, is_added)); }

/// Follows the pen until something happens. `None` once the session is over.
pub fn next_event(session: i32) -> Result<Option<Event>> {
    let mut follower = FOLLOWER.lock().unwrap_or_else(PoisonError::into_inner);

    loop {
        let control = control();

        if control.session != session {
            *follower = None;
            return Ok(None);
        }

        let Some(options) = control.settings else {
            // Closes the devices, without keeping others from changing the settings.
            if follower.is_some() {
                drop(control);
                *follower = None;
                continue;
            }

            drop(CHANGED.wait(control).unwrap_or_else(PoisonError::into_inner));
            continue;
        };

        drop(control);

        if follower.is_none() {
            *follower = Some(Follower::open()?);
        }

        let Some(open) = follower.as_mut() else { continue };

        match open.step(options) {
            Ok(None) => {}
            Ok(event) => return Ok(event),

            Err(error) => {
                *follower = None;
                return Err(error);
            }
        }
    }
}

/**************************************************************************************************/

fn control() -> MutexGuard<'static, Control> {
    CONTROL.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Some of the pixels, spread over all of them.
fn probes(pixels: &Pixels) -> impl Iterator<Item = (i32, i32)> {
    pixels.iter().copied().step_by((pixels.len() / PROBES).max(1))
}

fn index(x: i32, y: i32) -> usize { (y * WIDTH + x) as usize }

fn join(area: Option<Rect>, (x, y): (i32, i32)) -> Option<Rect> {
    let pixel = Rect::new(x, y, x, y);
    area.zip(pixel).map(|(area, pixel)| area.join(pixel)).or(area).or(pixel)
}

/// Darkens the page as well, in case the ink is emptied.
fn cover(layer: &Layer, covered: &mut [u8], x: i32, y: i32) {
    if let Some(old) = layer.cover(x, y) {
        covered[index(x, y)] = old;
    }
}

fn added_lines() -> MutexGuard<'static, Vec<(i32, bool)>> {
    ADDED.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The pixels of a line, as the note app draws it.
fn pixels(
    line: [Point; 2],
    style: Style,
    thickness: f64,
) -> impl Iterator<Item = (i32, i32)> + use<> {
    let bars = bars(line, style, thickness);
    let is_solid = bars.is_empty();
    let bars = if is_solid {
        vec![(line, (thickness / 100.0).max(1.0))]
    } else {
        bars
    };

    bars.into_iter()
        .flat_map(move |(line, thickness)| fill(line, thickness / 2.0, is_solid))
}

/// The pixels of the dot at a point that was tapped.
fn dot(at: Point, thickness: f64) -> impl Iterator<Item = (i32, i32)> + use<> {
    let radius = MARK_RADIUS.max(thickness / 200.0 + MARK_MARGIN);
    // Needs some direction.
    fill([at, Point { x: at.x + 1e-3, ..at }], radius, true)
}

/// The pixels within some distance of a line, with round ends or straight ones.
fn fill(
    [a, b]: [Point; 2],
    radius: f64,
    is_round: bool,
) -> impl Iterator<Item = (i32, i32)> + use<> {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let length = dx.hypot(dy).max(f64::MIN_POSITIVE);
    let (left, right) = (a.x.min(b.x) - radius, a.x.max(b.x) + radius);
    let rows = (a.y.min(b.y) - radius).floor() as i32..(a.y.max(b.y) + radius).ceil() as i32;

    rows.flat_map(move |row| {
        let y = f64::from(row) + 0.5 - a.y;

        // Long lines would take too long otherwise.
        let (from, to) = if dy == 0.0 {
            (left, right)
        } else {
            let (middle, reach) = (a.x + y * dx / dy, radius * length / dy.abs());
            (left.max(middle - reach), right.min(middle + reach))
        };

        (from.floor() as i32..to.ceil() as i32).filter_map(move |column| {
            let x = f64::from(column) + 0.5 - a.x;
            let (along, across) = ((x * dx + y * dy) / length, (y * dx - x * dy) / length);
            let beyond = along - along.clamp(0.0, length);
            let is_inside = beyond.hypot(across) <= radius && (is_round || beyond == 0.0);
            is_inside.then_some((column, row))
        })
    })
}

/// The width and height of the display as turned.
fn screen(rotation: u32) -> (u32, u32) {
    let (long, short) = (WIDTH as u32, HEIGHT as u32);
    if rotation.is_multiple_of(2) {
        (short, long)
    } else {
        (long, short)
    }
}

/// The panel is built in as if turned by a quarter.
fn to_panel(x: i32, y: i32, rotation: u32) -> (i32, i32) {
    match rotation % 4 {
        0 => (y, HEIGHT - 1 - x),
        1 => (x, y),
        2 => (WIDTH - 1 - y, x),
        _ => (WIDTH - 1 - x, HEIGHT - 1 - y),
    }
}

fn to_screen(x: i32, y: i32, rotation: u32) -> Point {
    let (x, y) = match rotation % 4 {
        0 => (HEIGHT - 1 - y, x),
        1 => (x, y),
        2 => (y, WIDTH - 1 - x),
        _ => (WIDTH - 1 - x, HEIGHT - 1 - y),
    };

    Point { x: x.into(), y: y.into() }
}

/**************************************************************************************************/

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    const OPTIONS: Options = Options {
        divisions: 1,
        is_free: false,
        is_tapping: false,
        style: Style::Solid,
        thickness: 400.0,
        rotation: 3,
        is_toolbar_right: false,
        is_busy: false,
    };

    /// A stroke between two places of the screen.
    fn stroke(from: (i32, i32), to: (i32, i32), options: Options) -> Stroke {
        stroke_after(None, from, to, options)
    }

    fn stroke_after(
        mark: Option<Mark>,
        from: (i32, i32),
        to: (i32, i32),
        options: Options,
    ) -> Stroke {
        let (x, y) = to_panel(from.0, from.1, options.rotation);
        let sample = Sample {
            x,
            y,
            is_touching: true,
            ..Sample::default()
        };
        let mut stroke = Stroke::new(&sample, options, mark);
        stroke.end = Point { x: to.0.into(), y: to.1.into() };
        stroke.update(options);
        stroke
    }

    #[test]
    fn turns_there_and_back() {
        for rotation in 0..4 {
            let (width, height) = screen(rotation);

            for (x, y) in [(0, 0), (width as i32 - 1, 7), (300, height as i32 - 1)] {
                let (across, down) = to_panel(x, y, rotation);
                assert!((0..WIDTH).contains(&across) && (0..HEIGHT).contains(&down));
                let back = to_screen(across, down, rotation);
                assert_eq!((back.x as i32, back.y as i32), (x, y));
            }
        }
    }

    #[test]
    fn turns_like_touches() {
        // `panel::turn` takes positions of the upright screen, which are those of rotation 0.
        for rotation in 0..4 {
            let upright = to_screen(700, 300, 0);
            let (width, height) = screen(rotation);
            let size = (f64::from(width), f64::from(height));
            let (x, y) = crate::panel::turn(upright.x, upright.y, rotation, size.0, size.1);
            let screen = to_screen(700, 300, rotation);
            assert!((screen.x - x).abs() <= 1.0 && (screen.y - y).abs() <= 1.0);
        }
    }

    #[test]
    fn solid_lines_are_as_thick_as_the_pen() {
        let line = [Point { x: 109.0, y: 112.0 }, Point { x: 168.0, y: 112.0 }];
        let pixels: Pixels = pixels(line, Style::Solid, 400.0).collect();
        let rows: HashSet<_> = pixels.iter().map(|p| p.1).collect();
        assert_eq!(rows, HashSet::from([110, 111, 112, 113]));
        assert!(pixels.contains(&(107, 111)) && !pixels.contains(&(107, 110)));
        assert_eq!(pixels.iter().map(|p| p.0).max(), Some(169));
    }

    #[test]
    fn fills_lines_of_any_direction() {
        let a = Point { x: 109.0, y: 230.0 };

        for (x, y) in [
            (109.0, 112.0),
            (286.0, 230.0),
            (286.0, 53.0),
            (168.0, 820.0),
            (40.0, 171.0),
        ] {
            let b = Point { x, y };
            let (dx, dy) = (b.x - a.x, b.y - a.y);

            let expected: HashSet<_> = (0..400)
                .flat_map(|x| (0..900).map(move |y| (x, y)))
                .filter(|&(x, y)| {
                    let (x, y) = (f64::from(x) + 0.5 - a.x, f64::from(y) + 0.5 - a.y);
                    let along = ((x * dx + y * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
                    (x - along * dx).hypot(y - along * dy) <= 2.0
                })
                .collect();

            let pixels: Pixels = pixels([a, b], Style::Solid, 400.0).collect();
            assert_eq!(pixels.len(), expected.len());
            assert_eq!(HashSet::from_iter(pixels), expected);
        }
    }

    #[test]
    fn dashes_have_gaps() {
        let line = [Point { x: 109.0, y: 112.0 }, Point { x: 109.0, y: 230.0 }];
        let pixels: Pixels = pixels(line, Style::Dashed, 400.0).collect();
        let rows: HashSet<_> = pixels.iter().map(|p| p.1).collect();
        assert!(rows.contains(&112) && rows.contains(&229) && rows.len() < 100);
    }

    #[test]
    fn finds_lines_on_the_page_but_not_the_grid() {
        let line = Settling::new(1, stroke((230, 300), (700, 310), OPTIONS).pixels);
        assert!(line.is_found(|x, y| line.pixels.contains(&(x, y))));
        assert!(!line.is_found(|_, _| false));
        // The grid is a pixel wide, this line 4.
        let row = line.pixels.iter().map(|p| p.1).min().unwrap() + 1;
        assert!(!line.is_found(|_, y| y == row));
    }

    #[test]
    fn only_changes_with_the_line() {
        let mut stroke = stroke((230, 300), (700, 310), OPTIONS);
        let line = stroke.line.unwrap();
        assert_eq!((line[0].x, line[1].x), (227.0, 699.0));
        stroke.end.x += 5.0;
        assert!(!stroke.update(OPTIONS));
        stroke.end.x += 40.0;
        assert!(stroke.update(OPTIONS));
        assert!(stroke.update(Options { thickness: 800.0, ..OPTIONS }));
        stroke.end.y += 400.0;
        assert!(stroke.update(OPTIONS));
        assert!(stroke.line.is_none() && stroke.pixels.is_empty());
    }

    #[test]
    fn taps_make_lines() {
        let tapping = Options { is_tapping: true, ..OPTIONS };
        assert!(stroke((230, 300), (233, 302), OPTIONS).mark().is_none());

        let first = stroke((230, 300), (233, 302), tapping);
        let mark = first.mark();
        assert_eq!(mark.unwrap().point, Point { x: 227.0, y: 289.0 });
        assert!(first.line.is_none() && first.pixels.len() > 100);

        let second = stroke_after(mark, (700, 330), (702, 331), tapping);
        let end = Point { x: 699.0, y: 289.0 };
        assert_eq!(second.line, Some([mark.unwrap().point, end]));
        assert!(second.mark().is_none());

        // The same point again.
        let same = stroke_after(mark, (225, 291), (225, 291), tapping);
        assert!(same.line.is_none() && same.mark().is_none());

        // Dragging still works, and only counts as that if it is long enough.
        let dragged = stroke((230, 300), (700, 310), tapping);
        assert!(dragged.line.is_some() && dragged.mark().is_none());
        assert!(stroke((230, 300), (500, 600), tapping).mark().is_none());

        let toolbar = stroke_after(mark, (60, 300), (60, 300), tapping);
        assert!(toolbar.line.is_none() && toolbar.mark().is_none());
    }

    #[test]
    fn leaves_the_toolbar_and_popover_alone() {
        let right = Options { is_toolbar_right: true, ..OPTIONS };
        let busy = Options { is_busy: true, ..OPTIONS };
        assert!(stroke((60, 300), (700, 300), OPTIONS).line.is_none());
        assert!(stroke((60, 300), (700, 300), right).line.is_some());
        assert!(stroke((1800, 300), (700, 300), right).line.is_none());
        assert!(stroke((230, 300), (700, 300), busy).line.is_none());
    }
}

/**************************************************************************************************/
