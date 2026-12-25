//! Snaps strokes to the grid of the 5 mm template.

/**************************************************************************************************/

mod android;
mod canvas;
mod grid;
pub mod panel;
mod snap;
mod style;

/**************************************************************************************************/

pub use crate::{
    grid::Grid,
    panel::Settings,
    snap::{Point, snap},
    style::{Style, bars, draw},
};

/**************************************************************************************************/
