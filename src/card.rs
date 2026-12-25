//! Shows the panel in the ink layer right after the tap on the button. Its window takes ten times
//! as long to get onto the display.

use std::{
    io::Result,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

use supernote_ink::{Image, Picture, Pixel, now};

use crate::{
    Rotation, Settings,
    canvas::Canvas,
    panel::{self, Place},
};

/**************************************************************************************************/

/// How often to look whether the ink was emptied.
const INTERVAL: Duration = Duration::from_millis(2);

/// How long to stay at least. The note app empties the ink some 40 and 220 ms after the tap.
const LEAST_TIME: Duration = Duration::from_millis(400);

/// How long the page has to have the window.
const SETTLE_TIME: Duration = Duration::from_millis(100);

/// When to give up on the window.
const MOST_TIME: Duration = Duration::from_millis(1500);

/**************************************************************************************************/

/// What was shown last or will be next, as preparing it takes too long after the tap.
static PREPARED: Mutex<Option<Card>> = Mutex::new(None);

/// Tells the thread that shows it to end.
static HIDDEN: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);

/**************************************************************************************************/

struct Card {
    settings: Settings,
    place: Place,
    rotation: Rotation,
    image: Option<Arc<Image>>,
}

impl Card {
    fn new(settings: Settings, place: Place, rotation: Rotation) -> Self {
        let image = Image::new(pixels(&panel::draw(settings), place, rotation));

        Self {
            settings,
            place,
            rotation,
            image: image.map(Arc::new),
        }
    }
}

/**************************************************************************************************/

/// Lets go of the ink. Has to be called before the window closes.
pub fn hide() {
    if let Some(is_hidden) = lock(&HIDDEN).take() {
        is_hidden.store(true, Ordering::Relaxed);
    }
}

/// Makes the next `show` fast, unless the button has moved since the last one.
pub fn prepare(settings: Settings) {
    let mut prepared = lock(&PREPARED);

    if let Some(card) = prepared.as_mut().filter(|card| card.settings != settings) {
        *card = Card::new(settings, card.place, card.rotation);
    }
}

/// Shows the panel until its window does.
pub fn show(settings: Settings, place: Place, rotation: Rotation) {
    hide();
    let is_hidden = Arc::new(AtomicBool::new(false));
    *lock(&HIDDEN) = Some(is_hidden.clone());

    // Without the ink there is still the window.
    thread::spawn(move || _ = follow(settings, place, rotation, &is_hidden));
}

/**************************************************************************************************/

fn follow(
    settings: Settings,
    place: Place,
    rotation: Rotation,
    is_hidden: &AtomicBool,
) -> Result<()> {
    let Some(image) = image(settings, place, rotation) else { return Ok(()) };
    let begin = now();
    let mut picture = Picture::show(image)?;
    let mut found = None;

    while !is_hidden.load(Ordering::Relaxed) && now() - begin < MOST_TIME {
        thread::sleep(INTERVAL);
        let is_busy = picture.repair();
        let time = now();
        found = picture.is_on_page().then(|| found.unwrap_or(time));
        let is_settled = found.is_some_and(|found| time - found >= SETTLE_TIME);

        if is_settled && !is_busy && time - begin >= LEAST_TIME {
            break;
        }
    }

    Ok(())
}

fn image(settings: Settings, place: Place, rotation: Rotation) -> Option<Arc<Image>> {
    let mut prepared = lock(&PREPARED);
    let wanted = (settings, place, rotation);
    let is_wanted = |card: &mut Card| (card.settings, card.place, card.rotation) == wanted;

    if !prepared.as_mut().is_some_and(is_wanted) {
        *prepared = Some(Card::new(settings, place, rotation));
    }

    prepared.as_ref()?.image.clone()
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Where the panel and its pointer are on the display.
fn pixels(panel: &Canvas, place: Place, rotation: Rotation) -> Vec<Pixel> {
    let (left, top) = (place.left as i32, place.top as i32);
    let side = panel::pointer_left(place.pointer) as i32;
    let pointer = panel::draw_pointer(place.pointer);
    let pointer = pointer.dots().map(|(x, y, is_black)| (x + side, y, is_black));

    panel
        .dots()
        .chain(pointer)
        .map(|(x, y, is_black)| {
            let (x, y) = rotation.to_panel(left + x, top + y);
            Pixel { x, y, is_black }
        })
        .collect()
}

/**************************************************************************************************/

#[cfg(test)]
mod tests {
    use supernote_ink::Rect;

    use super::*;

    #[test]
    fn covers_the_window() {
        let panel = panel::draw(Settings::default());

        for rotation in (0..4).map(Rotation::new) {
            let (width, height) = rotation.size();
            let place = panel::place(48.0, 700.0, width.into(), height.into());
            let pixels = pixels(&panel, place, rotation);
            assert!(pixels.len() > panel.dots().count());

            let corners = [(0, 0), (panel::WIDTH as i32, panel::HEIGHT as i32)];

            let [a, b] = corners
                .map(|(x, y)| rotation.to_panel(place.left as i32 + x, place.top as i32 + y));

            let window = Rect::around(&[a, b]).unwrap();
            assert!(pixels.iter().all(|p| window.index(p.x, p.y).is_some()));
        }
    }
}

/**************************************************************************************************/
