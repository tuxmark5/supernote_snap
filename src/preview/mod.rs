//! Follows the pen and shows the line that a stroke would become in the ink layer of the display.

/**************************************************************************************************/

mod follower;
mod input;
mod overlay;
mod raster;
#[cfg(all(feature = "replay", target_os = "android"))]
mod replay;
mod session;
mod settling;
mod stroke;

/**************************************************************************************************/

pub use self::{
    follower::{Event, Finished},
    session::{added, next_event, set, start, stop},
    stroke::Options,
};

use self::{
    follower::Follower,
    input::Input,
    overlay::Overlay,
    settling::Settling,
    stroke::{Mark, Stroke},
};

/**************************************************************************************************/

/// Pixels of the panel, sorted.
type Pixels = Vec<(i32, i32)>;

/**************************************************************************************************/
