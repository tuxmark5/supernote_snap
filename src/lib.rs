//! Snaps strokes to the grid of the template: the 5 mm one, or an isometric one.

/**************************************************************************************************/

pub mod panel;
pub mod preview;

mod android;
mod canvas;
mod card;
mod fill;
mod geometry;
mod grid;
mod icon;
mod region;
mod rotation;
mod selection;
mod settings;
mod snap;
mod style;
mod template;
mod view;

/**************************************************************************************************/

pub use crate::{
    fill::Fill,
    geometry::{Line, Point},
    grid::Grid,
    icon::{ICON, icon},
    rotation::Rotation,
    selection::align,
    settings::Settings,
    snap::{connect, is_tap, snap},
    style::{Style, UNITS_PER_PIXEL, bars, draw},
    template::Template,
    view::View,
};

/**************************************************************************************************/
