//! The native methods of `Snapper`. Settings are divisions of the grid and a number for the style.

use jni::{
    Env, EnvUnowned,
    errors::{Result, ThrowRuntimeExAndDefault},
    objects::{JClass, JIntArray},
    sys::{jfloat, jint},
};

use crate::{
    Grid, Point, Settings, Style, bars, draw,
    panel::{self, Pointer},
    snap,
};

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
        let stroke = to_points(env, &stroke)?;

        let line = match stroke[..] {
            [a, b] => to_grid(width, height, divisions).and_then(|grid| snap(a, b, &grid)),
            _ => None,
        };

        line.map_or_else(|| Ok(JIntArray::default()), |line| points(env, &line))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/**************************************************************************************************/

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_linesnap_Snapper_draw<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    line: JIntArray<'local>,
    style: jint,
    thickness: jint,
) -> JIntArray<'local> {
    env.with_env(|env| -> Result<_> {
        let mut ends = [0; 4];
        line.get_region(env, 0, &mut ends)?;
        let [ax, ay, bx, by] = ends.map(f64::from);
        let line = [Point { x: ax, y: ay }, Point { x: bx, y: by }];

        points(env, &draw(line, to_style(style), thickness.into()))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/**************************************************************************************************/

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_linesnap_Snapper_panelWidth<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
) -> jint {
    panel::WIDTH as jint
}

/**************************************************************************************************/

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_linesnap_Snapper_bars<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    line: JIntArray<'local>,
    style: jint,
    thickness: jint,
) -> JIntArray<'local> {
    env.with_env(|env| -> Result<_> {
        let line = to_points(env, &line)?;
        let bars = match line[..] {
            [a, b] => bars([a, b], to_style(style), thickness.into()),
            _ => Vec::new(),
        };
        let values: Vec<_> = bars.as_flattened().iter().map(|at| at.round() as jint).collect();
        ints(env, &values)
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/**************************************************************************************************/

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_linesnap_Snapper_turn<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    x: jint,
    y: jint,
    quarters: jint,
    width: jint,
    height: jint,
) -> JIntArray<'local> {
    env.with_env(|env| {
        let [x, y, width, height] = [x, y, width, height].map(f64::from);
        let (x, y) = panel::turn(x, y, quarters.max(0) as u32, width, height);
        ints(env, &[x, y].map(|at| at.round() as jint))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/**************************************************************************************************/

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_linesnap_Snapper_place<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    x: jint,
    y: jint,
    quarters: jint,
    width: jint,
    height: jint,
) -> JIntArray<'local> {
    env.with_env(|env| {
        let [x, y, width, height] = [x, y, width, height].map(f64::from);

        let (x, y) = if x < 0.0 {
            (0.0, height / 2.0)
        } else {
            panel::turn(x, y, quarters.max(0) as u32, width, height)
        };

        let place = panel::place(x, y, width, height);
        let pointer = place.pointer;

        ints(
            env,
            &[
                place.left as jint,
                place.top as jint,
                pointer.is_right.into(),
                pointer.y as jint,
            ],
        )
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/**************************************************************************************************/

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_linesnap_Snapper_panel<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    divisions: jint,
    style: jint,
) -> JIntArray<'local> {
    env.with_env(|env| ints(env, &panel::draw(to_settings(divisions, style)).to_argb()))
        .resolve::<ThrowRuntimeExAndDefault>()
}

/**************************************************************************************************/

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_linesnap_Snapper_pointer<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    is_right: jint,
    y: jint,
) -> JIntArray<'local> {
    env.with_env(|env| {
        let pointer = Pointer { is_right: is_right != 0, y: y.into() };
        ints(env, &panel::draw_pointer(pointer).to_argb())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/**************************************************************************************************/

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_linesnap_Snapper_icon<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    divisions: jint,
    style: jint,
) -> JIntArray<'local> {
    env.with_env(|env| ints(env, &panel::icon(to_settings(divisions, style)).to_argb()))
        .resolve::<ThrowRuntimeExAndDefault>()
}

/**************************************************************************************************/

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_linesnap_Snapper_tap<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    x: jfloat,
    y: jfloat,
    divisions: jint,
    style: jint,
) -> JIntArray<'local> {
    env.with_env(
        |env| match panel::tap(x.into(), y.into(), to_settings(divisions, style)) {
            Some(chosen) => ints(env, &[chosen.divisions as jint, chosen.style as jint]),
            None => Ok(JIntArray::default()),
        },
    )
    .resolve::<ThrowRuntimeExAndDefault>()
}

/**************************************************************************************************/

fn to_settings(divisions: jint, style: jint) -> Settings {
    Settings {
        divisions: divisions.max(0) as u32,
        style: to_style(style),
    }
}

/**************************************************************************************************/

fn to_style(number: jint) -> Style {
    [Style::Solid, Style::Dashed, Style::Dotted, Style::Double]
        .into_iter()
        .find(|&style| style as jint == number)
        .unwrap_or(Style::Solid)
}

/**************************************************************************************************/

/// An array of x, y, x, y…
fn points<'local>(env: &mut Env<'local>, points: &[Point]) -> Result<JIntArray<'local>> {
    let values: Vec<_> =
        points.iter().flat_map(|p| [p.x, p.y]).map(|at| at.round() as jint).collect();

    ints(env, &values)
}

/**************************************************************************************************/

fn ints<'local>(env: &mut Env<'local>, values: &[jint]) -> Result<JIntArray<'local>> {
    let array = env.new_int_array(values.len())?;
    array.set_region(env, 0, values)?;
    Ok(array)
}

/**************************************************************************************************/

fn to_points(env: &Env, values: &JIntArray) -> Result<Vec<Point>> {
    let mut buffer = vec![0; values.len(env)?];
    values.get_region(env, 0, &mut buffer)?;

    Ok(buffer
        .as_chunks()
        .0
        .iter()
        .map(|&[x, y]| Point { x: x.into(), y: y.into() })
        .collect())
}

/**************************************************************************************************/

fn to_grid(width: jint, height: jint, divisions: jint) -> Option<Grid> {
    let [width, height, divisions] = [width, height, divisions].map(|n| n.max(0) as u32);
    Grid::new(width, height, divisions)
}

/**************************************************************************************************/
