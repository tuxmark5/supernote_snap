//! What Java calls, from several threads: one waits in `next_event`, others change the settings
//! meanwhile.

use std::{
    io::Result,
    mem::take,
    sync::{Condvar, Mutex, MutexGuard, PoisonError},
};

use crate::preview::{Event, Follower, Options};

/**************************************************************************************************/

static CONTROL: Mutex<Control> = Mutex::new(Control { session: 0, options: None });
static CHANGED: Condvar = Condvar::new();

/// Lines by their numbers, and whether they were added or given up.
static ADDED: Mutex<Vec<(i32, bool)>> = Mutex::new(Vec::new());

static FOLLOWER: Mutex<Option<Follower>> = Mutex::new(None);

/**************************************************************************************************/

struct Control {
    /// Goes up with each start of the plugin, which may happen within one process.
    session: i32,

    /// `None` while the pen is free to write.
    options: Option<Options>,
}

/**************************************************************************************************/

/// Starts anew; whatever an earlier session still waits for ends.
pub fn start() -> i32 {
    let mut control = control();
    control.session += 1;
    control.options = None;
    CHANGED.notify_all();
    control.session
}

/// Lets the pen draw lines, or not with `None`.
pub fn set(session: i32, options: Option<Options>) {
    let mut control = control();

    if control.session == session {
        control.options = options;
        CHANGED.notify_all();
    }
}

/// Follows the pen until something happens. `None` once the session is over.
pub fn next_event(session: i32) -> Result<Option<Event>> {
    let mut follower = FOLLOWER.lock().unwrap_or_else(PoisonError::into_inner);

    loop {
        let control = control();

        if control.session != session {
            *follower = None;
            return Ok(None);
        }

        let Some(options) = control.options else {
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

        // Not below, where the lock would last as long as the step.
        let added = take(&mut *added_lines());

        match open.step(options, &added) {
            Ok(None) => {}
            Ok(event) => return Ok(event),

            Err(error) => {
                *follower = None;
                return Err(error);
            }
        }
    }
}

/// Tells that the note app has a line now, or that it will not get it.
pub fn added(id: i32, is_added: bool) { added_lines().push((id, is_added)); }

pub fn stop(session: i32) {
    let mut control = control();

    if control.session == session {
        control.session += 1;
        control.options = None;
        CHANGED.notify_all();
    }
}

/**************************************************************************************************/

fn added_lines() -> MutexGuard<'static, Vec<(i32, bool)>> {
    ADDED.lock().unwrap_or_else(PoisonError::into_inner)
}

fn control() -> MutexGuard<'static, Control> {
    CONTROL.lock().unwrap_or_else(PoisonError::into_inner)
}

/**************************************************************************************************/
