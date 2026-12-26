use std::{collections::VecDeque, io::Result, time::Duration};

use supernote_ink::{Sample, now};

use crate::{
    Line, Point, View,
    preview::{Input, Mark, Options, Overlay, Pixels, Stroke},
};

/**************************************************************************************************/

/// How often to look at the settings while the pen is away.
const TIMEOUT: Duration = Duration::from_millis(50);

/// How often to look whether the ink was emptied. A line that was missing for 34 ms was turned
/// white and black again by the panel, which left it gray; 14 ms did no harm.
const REPAIR_INTERVAL: Duration = Duration::from_millis(2);

/// How often to report a pen that stays above the screen.
const NEAR_INTERVAL: Duration = Duration::from_millis(200);

/// How often to report a pen that just touched the screen, and for how long. The first time after
/// the note was opened or came back, the note app answers that by allowing it to write, some 20 ms
/// later.
const TOUCH_INTERVAL: Duration = Duration::from_millis(20);
const TOUCH_TIME: Duration = Duration::from_millis(300);

/**************************************************************************************************/

#[derive(Clone, Debug)]
pub enum Event {
    Line(Finished),

    /// A tap on something to fill, on the screen.
    Fill(Point),

    /// The pen is about to touch the screen or just did, so the note app has to be kept from
    /// writing: it allows that again by itself, such as after a change of pens or pages.
    Near,
}

/**************************************************************************************************/

/// A line of the page that is finished.
#[derive(Clone, Debug)]
pub struct Finished {
    /// For `added`.
    pub id: i32,

    /// On the page.
    pub line: Line,

    /// From when the pen reported something until the change was in the ink layer.
    pub delays: Vec<Duration>,
}

/**************************************************************************************************/

/// Has the devices open, so it only exists while lines are drawn.
pub struct Follower {
    input: Input,
    overlay: Overlay,
    stroke: Option<Stroke>,

    /// What the screen showed last.
    view: Option<View>,

    /// The first point of a line that waits for the second.
    mark: Option<Mark>,

    /// Finished strokes that were not returned yet: several may end before anyone looks.
    finished: VecDeque<Event>,

    /// How many lines there were.
    count: i32,

    /// When the pen was last reported to be near.
    near: Duration,
}

impl Follower {
    pub fn open() -> Result<Self> {
        Ok(Self {
            overlay: Overlay::open()?,
            input: Input::open()?,
            stroke: None,
            view: None,
            mark: None,
            finished: VecDeque::new(),
            count: 0,
            near: Duration::ZERO,
        })
    }

    /// Waits a moment for the pen. Takes which lines were added or given up.
    pub fn step(&mut self, options: Options, added: &[(i32, bool)]) -> Result<Option<Event>> {
        let timeout = if !self.finished.is_empty() {
            Duration::ZERO
        } else if self.overlay.is_idle() {
            TIMEOUT
        } else {
            REPAIR_INTERVAL
        };

        let mut samples = Vec::new();
        self.input.read(timeout, &mut samples)?;

        // Lines that the note app adds from here on are drawn elsewhere.
        if self.view.replace(options.view).is_some_and(|view| view != options.view) {
            self.overlay.clear();
        }

        self.follow(&samples, options);

        // It would stay forever if the user has changed their mind, or turned the page.
        if self.mark.take_if(|mark| !mark.is_wanted(options)).is_some() {
            self.overlay.show(Pixels::new());
        }

        self.overlay.update(added);

        if let Some(stroke) = &mut self.stroke
            && stroke.update(options)
        {
            self.overlay.show(stroke.pixels.clone());
            let delay = samples.last().map(|sample| now().saturating_sub(sample.time));
            stroke.delays.extend(delay);
        }

        if let Some(event) = self.finished.pop_front() {
            return Ok(Some(event));
        }

        Ok(self.is_near(&samples).then_some(Event::Near))
    }

    /// Moves the stroke along, and finishes it once the pen was lifted.
    fn follow(&mut self, samples: &[Sample], options: Options) {
        for sample in samples {
            if sample.is_touching {
                self.stroke
                    .get_or_insert_with(|| Stroke::new(sample, options, self.mark.take()))
                    .move_to(sample);
            } else if let Some(stroke) = self.stroke.take() {
                let event = self.finish(stroke, options);
                self.finished.extend(event);
            }
        }
    }

    fn finish(&mut self, mut stroke: Stroke, options: Options) -> Option<Event> {
        stroke.update(options);
        self.mark = stroke.mark();
        let line = stroke.line();

        if line.is_none() && self.mark.is_none() {
            stroke.pixels.clear();
        }

        let filling = stroke.filling(options.settings);
        self.overlay.show(stroke.pixels);

        if let Some(point) = filling {
            return Some(Event::Fill(point));
        }

        let line = line?;
        self.count = self.count.wrapping_add(1);
        self.overlay.keep(self.count);

        Some(Event::Line(Finished {
            id: self.count,
            line,
            delays: stroke.delays,
        }))
    }

    /// Whether to report that the pen is close.
    fn is_near(&mut self, samples: &[Sample]) -> bool {
        let time = now();
        let is_above = samples.last().is_some_and(|sample| !sample.is_touching);
        let is_new = self.stroke.as_ref().is_some_and(|stroke| stroke.is_new(TOUCH_TIME));

        let interval = if is_new {
            TOUCH_INTERVAL
        } else {
            NEAR_INTERVAL
        };

        let is_due = (is_above || is_new) && time.saturating_sub(self.near) >= interval;

        if is_due {
            self.near = time;
        }

        is_due
    }
}

/**************************************************************************************************/
