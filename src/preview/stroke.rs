use std::time::Duration;

use supernote_ink::{HEIGHT, Sample, WIDTH, now};

use crate::{
    Grid, Line, Point, Settings, Template, View, connect, is_tap,
    preview::{Pixels, raster},
    snap,
};

/**************************************************************************************************/

/// The width of the toolbar at a side of the screen, in pixels.
const TOOLBAR: f64 = 100.0;

/// The longest stroke that still counts as a tap to fill something, in pixels.
const MAX_TAP: f64 = 35.0;

/// How long the first point of a line waits for the second.
const MARK_TIME: Duration = Duration::from_secs(10);

/**************************************************************************************************/

/// The settings, and what else decides on how strokes become lines.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    pub settings: Settings,

    /// Of the page that is open.
    pub template: Template,

    /// In the units of the note.
    pub thickness: f64,

    /// Which part of the page is on the screen.
    pub view: View,

    pub is_toolbar_right: bool,

    /// Something else is open that takes the pen.
    pub is_busy: bool,
}

/**************************************************************************************************/

/// A point of the grid that was tapped.
#[derive(Clone, Copy, Debug)]
pub struct Mark {
    /// On the page.
    point: Point,

    template: Template,
    view: View,
    begin: Duration,
}

impl Mark {
    pub fn is_wanted(&self, options: Options) -> bool {
        options.settings.is_tapping
            && options.settings.has_lines()
            && !options.is_busy
            && options.template == self.template
            && options.view == self.view
            && now().saturating_sub(self.begin) < MARK_TIME
    }
}

/**************************************************************************************************/

/// What a stroke stands for, on the page.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Shape {
    Dot(Point),
    Line(Line),
}

/**************************************************************************************************/

pub struct Stroke {
    /// Of the panel, sorted.
    pub pixels: Pixels,

    /// How long changes took to show.
    pub delays: Vec<Duration>,

    template: Template,
    view: View,
    begin: Duration,

    /// Whether it began where lines may be drawn.
    is_allowed: bool,

    /// On the screen.
    start: Point,
    end: Point,

    /// Where the line begins if that was tapped before, on the page.
    from: Option<Point>,

    shape: Option<Shape>,

    /// What `pixels` were made for.
    drawn: Option<(Shape, Options)>,
}

impl Stroke {
    pub fn new(sample: &Sample, options: Options, mark: Option<Mark>) -> Self {
        let start = options.view.rotation.to_screen(sample.x, sample.y);
        let (width, _) = options.view.rotation.size();

        let is_on_toolbar = if options.is_toolbar_right {
            start.x > f64::from(width) - TOOLBAR
        } else {
            start.x < TOOLBAR
        };

        Self {
            pixels: Pixels::new(),
            delays: Vec::new(),
            template: options.template,
            view: options.view,
            begin: now(),
            is_allowed: !is_on_toolbar && !options.is_busy && !sample.is_eraser,
            start,
            end: start,
            from: mark.filter(|mark| mark.is_wanted(options)).map(|mark| mark.point),
            shape: None,
            drawn: None,
        }
    }

    pub fn is_new(&self, time: Duration) -> bool {
        self.is_allowed && now().saturating_sub(self.begin) < time
    }

    /// On the page.
    pub fn line(&self) -> Option<Line> {
        match self.shape? {
            Shape::Dot(_) => None,
            Shape::Line(line) => Some(line),
        }
    }

    /// The point that waits for another one once the pen is lifted. A second tap on it takes it
    /// back.
    pub fn mark(&self) -> Option<Mark> {
        match self.shape? {
            Shape::Dot(point) if self.from.is_none() => Some(Mark {
                point,
                template: self.template,
                view: self.view,
                begin: now(),
            }),

            _ => None,
        }
    }

    /// Where on the screen to fill the page, if the stroke was a tap and meant for that.
    pub fn filling(&self, settings: Settings) -> Option<Point> {
        let (dx, dy) = (self.end.x - self.start.x, self.end.y - self.start.y);
        let is_tap = dx.hypot(dy) <= MAX_TAP;
        (settings.fill.is_some() && self.is_allowed && is_tap).then_some(self.start)
    }

    pub fn move_to(&mut self, sample: &Sample) {
        self.end = self.view.rotation.to_screen(sample.x, sample.y);
    }

    /// Snaps it again. Returns whether it looks different.
    pub fn update(&mut self, options: Options) -> bool {
        // The page may have been turned or moved just before.
        self.template = options.template;

        if options.view.rotation == self.view.rotation {
            self.view = options.view;
        }

        self.shape = self.snap(options.settings);
        let drawn = self.shape.map(|shape| (shape, options));

        if drawn == self.drawn {
            return false;
        }

        self.pixels = self.shape.map_or_else(Pixels::new, |shape| self.rasterize(shape, options));
        self.drawn = drawn;
        true
    }

    fn snap(&self, settings: Settings) -> Option<Shape> {
        if !self.is_allowed || !settings.has_lines() {
            return None;
        }

        let (width, height) = self.view.page_size();
        let [start, end] = [self.start, self.end].map(|p| self.view.to_page(p));
        let grid = Grid::new(self.template, width, height, settings.divisions)?;

        let line = match self.from {
            Some(from) => connect(from, end, &grid, settings.is_free),
            None => snap(start, end, &grid, settings.is_free),
        };

        let is_tap = settings.is_tapping && is_tap(start, end, &grid);
        let point = self.from.or_else(|| is_tap.then(|| grid.snap(start)));
        line.map(Shape::Line).or(point.map(Shape::Dot))
    }

    fn rasterize(&self, shape: Shape, options: Options) -> Pixels {
        let mut pixels = match shape {
            Shape::Dot(point) => raster::dot(point, options.thickness, self.view),
            Shape::Line(line) => raster::line(
                line,
                options.settings.style,
                options.thickness,
                options.template,
                self.view,
            ),
        };

        for (x, y) in &mut pixels {
            (*x, *y) = self.view.rotation.to_panel(*x, *y);
        }

        pixels.retain(|(x, y)| (0..WIDTH).contains(x) && (0..HEIGHT).contains(y));
        pixels.sort_unstable();
        pixels.dedup();
        pixels
    }
}

/**************************************************************************************************/

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Fill, Rotation, Style};

    const OPTIONS: Options = Options {
        settings: Settings {
            divisions: 1,
            is_free: false,
            is_tapping: false,
            style: Style::Solid,
            fill: None,
        },
        template: Template::Square,
        thickness: 400.0,
        view: View::whole(Rotation::new(3)),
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
        let (x, y) = options.view.rotation.to_panel(from.0, from.1);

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
    fn only_changes_with_the_line() {
        let mut stroke = stroke((230, 300), (700, 310), OPTIONS);
        let line = stroke.line().unwrap();
        assert_eq!((line[0].x, line[1].x), (227.0, 699.0));
        stroke.end.x += 5.0;
        assert!(!stroke.update(OPTIONS));
        stroke.end.x += 40.0;
        assert!(stroke.update(OPTIONS));
        assert!(stroke.update(Options { thickness: 800.0, ..OPTIONS }));
        stroke.end.y += 400.0;
        assert!(stroke.update(OPTIONS));
        assert!(stroke.line().is_none() && stroke.pixels.is_empty());
    }

    #[test]
    fn taps_make_lines() {
        let tapping = Options {
            settings: Settings { is_tapping: true, ..OPTIONS.settings },
            ..OPTIONS
        };
        assert!(stroke((230, 300), (233, 302), OPTIONS).mark().is_none());

        let first = stroke((230, 300), (233, 302), tapping);
        let mark = first.mark();
        assert_eq!(mark.unwrap().point, Point { x: 227.0, y: 289.0 });
        assert!(first.line().is_none() && first.pixels.len() > 100);

        let second = stroke_after(mark, (700, 330), (702, 331), tapping);
        let end = Point { x: 699.0, y: 289.0 };
        assert_eq!(second.line(), Some([mark.unwrap().point, end]));
        assert!(second.mark().is_none());

        // The same point again.
        let same = stroke_after(mark, (225, 291), (225, 291), tapping);
        assert!(same.line().is_none() && same.mark().is_none());

        // Dragging still works, and only counts as that if it is long enough.
        let dragged = stroke((230, 300), (700, 310), tapping);
        assert!(dragged.line().is_some() && dragged.mark().is_none());
        assert!(stroke((230, 300), (500, 600), tapping).mark().is_none());

        let toolbar = stroke_after(mark, (60, 300), (60, 300), tapping);
        assert!(toolbar.line().is_none() && toolbar.mark().is_none());
    }

    #[test]
    fn taps_fill_instead() {
        let settings = Settings {
            fill: Some(Fill::Black),
            is_tapping: true,
            ..OPTIONS.settings
        };

        let filling = Options { settings, ..OPTIONS };
        let fill = |from, to, options: Options| stroke(from, to, options).filling(options.settings);

        let tap = stroke((230, 300), (233, 302), filling);
        assert_eq!(tap.filling(settings), Some(Point { x: 230.0, y: 300.0 }));
        assert!(tap.mark().is_none() && tap.line().is_none() && tap.pixels.is_empty());

        assert_eq!(fill((230, 300), (700, 310), filling), None);
        assert!(stroke((230, 300), (700, 310), filling).line().is_none());
        assert_eq!(fill((230, 300), (230, 300), OPTIONS), None);
        assert_eq!(fill((60, 300), (60, 300), filling), None);
        assert_eq!(
            fill((230, 300), (230, 300), Options { is_busy: true, ..filling }),
            None
        );
    }

    #[test]
    fn follows_the_template() {
        let isometric = Options { template: Template::Isometric, ..OPTIONS };
        let line = |to, options| {
            stroke((943, 700), to, options).line().map(|line| line.map(|p| (p.x, p.y)))
        };

        let middle = (936.0, 702.0);
        assert_eq!(
            line((1140, 825), isometric),
            Some([middle, (1144.0, 822.0)])
        );
        assert_eq!(
            line((1140, 590), isometric),
            Some([middle, (1144.0, 582.0)])
        );
        assert_eq!(line((730, 590), isometric), Some([middle, (728.0, 582.0)]));
        assert_eq!(line((930, 950), isometric), Some([middle, (936.0, 942.0)]));
        assert_eq!(line((1300, 700), isometric), None);

        // The template is only known a moment later.
        let mut late = stroke((943, 700), (930, 950), OPTIONS);
        assert!(late.update(isometric));
        assert_eq!(late.line().unwrap()[1], Point { x: 936.0, y: 942.0 });

        let settings = Settings { is_tapping: true, ..OPTIONS.settings };
        let tapping = Options { settings, ..isometric };
        let mark = stroke((943, 700), (943, 700), tapping).mark().unwrap();
        assert_eq!(mark.point, Point { x: 936.0, y: 702.0 });
        assert!(mark.is_wanted(tapping));
        assert!(!mark.is_wanted(Options { template: Template::Square, ..tapping }));
    }

    #[test]
    fn follows_pages_that_are_moved() {
        let view = |x| View::new(Rotation::new(0), 2000, (x, 0));
        let moved = |x| Options { view: view(x), ..OPTIONS };
        let ends = |stroke: &Stroke| stroke.line().map(|line| line.map(|p| (p.x, p.y)));

        // On the page from (227, 289) to (699, 289): 4 / 3 of that on the screen, less the offset.
        let mut stroke = stroke((310, 380), (940, 390), moved(0));
        assert_eq!(ends(&stroke), Some([(227.0, 289.0), (699.0, 289.0)]));
        assert!(stroke.pixels.iter().all(|&(_, y)| (1404 - 935..1404 - 300).contains(&y)));

        // The offset is only known a moment later.
        assert!(stroke.update(moved(600)));
        assert_eq!(ends(&stroke), Some([(699.0, 289.0), (1171.0, 289.0)]));
    }

    #[test]
    fn leaves_the_toolbar_and_popover_alone() {
        let right = Options { is_toolbar_right: true, ..OPTIONS };
        let busy = Options { is_busy: true, ..OPTIONS };
        assert!(stroke((60, 300), (700, 300), OPTIONS).line().is_none());
        assert!(stroke((60, 300), (700, 300), right).line().is_some());
        assert!(stroke((1800, 300), (700, 300), right).line().is_none());
        assert!(stroke((230, 300), (700, 300), busy).line().is_none());
    }
}

/**************************************************************************************************/
