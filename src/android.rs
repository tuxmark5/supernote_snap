//! The native methods of `Snapper`. Settings are divisions of the grid, whether lines
//! may go in any direction, whether taps make lines, and a number for the style.

use std::time::Duration;

use jni::{
    Env, EnvUnowned,
    errors::{Result, ThrowRuntimeExAndDefault},
    objects::{JClass, JIntArray},
    sys::{jboolean, jfloat, jint},
};

use crate::{
    Point, Settings, Style, draw,
    panel::{self, Pointer},
    preview::{self, Event, Finished, Options},
};

/**************************************************************************************************/

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_linesnap_Snapper_start<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
) -> jint {
    preview::start()
}

/**************************************************************************************************/

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_linesnap_Snapper_stop<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
    session: jint,
) {
    preview::stop(session);
}

/**************************************************************************************************/

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_linesnap_Snapper_set<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
    session: jint,
    divisions: jint,
    is_free: jboolean,
    is_tapping: jboolean,
    style: jint,
    thickness: jint,
    rotation: jint,
    is_toolbar_right: jboolean,
    is_busy: jboolean,
) {
    let options = (divisions > 0).then(|| Options {
        divisions: divisions as u32,
        is_free,
        is_tapping,
        style: to_style(style),
        thickness: thickness.into(),
        rotation: rotation.max(0) as u32,
        is_toolbar_right,
        is_busy,
    });

    preview::set(session, options);
}

/**************************************************************************************************/

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_linesnap_Snapper_added<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
    id: jint,
    is_added: jboolean,
) {
    preview::added(id, is_added);
}

/**************************************************************************************************/

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_linesnap_Snapper_nextEvent<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    session: jint,
) -> JIntArray<'local> {
    env.with_env(|env| -> Result<_> {
        // The exception is all that Java gets to see.
        let event = preview::next_event(session).unwrap_or_else(|error| panic!("{error}"));

        let Finished { id, line, mut delays } = match event {
            Some(Event::Line(finished)) => finished,
            Some(Event::Near) => return ints(env, &[]),
            None => return Ok(JIntArray::default()),
        };

        delays.sort();
        let micros = |at: Option<&Duration>| at.map_or(0, |delay| delay.as_micros() as jint);
        let ends = line.iter().flat_map(|p| [p.x, p.y]).map(|at| at.round() as jint);
        let (median, most) = (micros(delays.get(delays.len() / 2)), micros(delays.last()));
        let values: Vec<_> = ends.chain([median, most, delays.len() as jint, id]).collect();

        ints(env, &values)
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
    is_free: jboolean,
    is_tapping: jboolean,
    style: jint,
) -> JIntArray<'local> {
    env.with_env(|env| {
        ints(
            env,
            &panel::draw(to_settings(divisions, is_free, is_tapping, style)).to_argb(),
        )
    })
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
    is_free: jboolean,
    is_tapping: jboolean,
    style: jint,
) -> JIntArray<'local> {
    env.with_env(|env| {
        ints(
            env,
            &panel::icon(to_settings(divisions, is_free, is_tapping, style)).to_argb(),
        )
    })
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
    is_free: jboolean,
    is_tapping: jboolean,
    style: jint,
) -> JIntArray<'local> {
    env.with_env(|env| {
        match panel::tap(
            x.into(),
            y.into(),
            to_settings(divisions, is_free, is_tapping, style),
        ) {
            Some(chosen) => ints(
                env,
                &[
                    chosen.divisions as jint,
                    chosen.is_free.into(),
                    chosen.is_tapping.into(),
                    chosen.style as jint,
                ],
            ),
            None => Ok(JIntArray::default()),
        }
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/**************************************************************************************************/

fn to_settings(divisions: jint, is_free: jboolean, is_tapping: jboolean, style: jint) -> Settings {
    Settings {
        divisions: divisions.max(0) as u32,
        is_free,
        is_tapping,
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
