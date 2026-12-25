//! The native methods of `Snapper`.

use jni::{
    EnvUnowned,
    errors::{Result, ThrowRuntimeExAndDefault},
    objects::{JClass, JIntArray},
    sys::jint,
};

use crate::{Grid, Point, snap};

/**************************************************************************************************/

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_linesnap_Snapper_snap<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    stroke: JIntArray<'local>,
    width: jint,
    height: jint,
    divisions: jint,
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

        let [width, height, divisions] = [width, height, divisions].map(|n| n.max(0) as u32);
        let grid = Grid::new(width, height, divisions);

        let Some([a, b]) = grid.and_then(|grid| snap(&stroke, &grid)) else {
            return Ok(JIntArray::default());
        };

        let line = env.new_int_array(4)?;
        line.set_region(env, 0, &[a.x, a.y, b.x, b.y].map(|at| at.round() as i32))?;
        Ok(line)
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/**************************************************************************************************/
