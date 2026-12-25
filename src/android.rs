//! The native methods of `Snapper`.

use std::sync::{Mutex, PoisonError};

use jni::{
    EnvUnowned,
    errors::{Error, Result, ThrowRuntimeExAndDefault},
    objects::{JClass, JIntArray, JString},
};

use crate::{Grid, Point, snap};

/**************************************************************************************************/

/// The grid of the page that is open.
static GRID: Mutex<Option<Grid>> = Mutex::new(None);

/**************************************************************************************************/

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_linesnap_Snapper_loadGrid<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    path: JString<'local>,
) -> JString<'local> {
    env.with_env(|env| -> Result<_> {
        let grid = Grid::from_png(path.try_to_string(env)?.as_ref())
            .map_err(|error| Error::ParseFailed(format!("template: {error}")))?;

        let size = grid
            .as_ref()
            .map(|grid| format!("{} x {} lines", grid.columns.len(), grid.rows.len()));

        *GRID.lock().unwrap_or_else(PoisonError::into_inner) = grid;

        match size {
            Some(size) => env.new_string(size),
            None => Ok(JString::default()),
        }
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_linesnap_Snapper_snap<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    stroke: JIntArray<'local>,
) -> JIntArray<'local> {
    env.with_env(|env| -> Result<_> {
        let mut values = vec![0; stroke.len(env)?];
        stroke.get_region(env, 0, &mut values)?;

        let stroke: Vec<_> = values
            .as_chunks()
            .0
            .iter()
            .map(|&[x, y]| Point { x: x.into(), y: y.into() })
            .collect();

        let grid = GRID.lock().unwrap_or_else(PoisonError::into_inner);

        let Some([a, b]) = grid.as_ref().and_then(|grid| snap(&stroke, grid)) else {
            return Ok(JIntArray::default());
        };

        let line = env.new_int_array(4)?;
        line.set_region(env, 0, &[a.x, a.y, b.x, b.y].map(|at| at.round() as i32))?;
        Ok(line)
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/**************************************************************************************************/
