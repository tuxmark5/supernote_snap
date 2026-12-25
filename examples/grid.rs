//! Prints the grid of a template: `cargo run --example grid template.png`.

use std::{env, error::Error};

use supernote_snap::Grid;

/**************************************************************************************************/

fn main() -> Result<(), Box<dyn Error>> {
    for path in env::args_os().skip(1) {
        println!("{:?}", Grid::from_png(path.as_ref())?);
    }

    Ok(())
}

/**************************************************************************************************/
