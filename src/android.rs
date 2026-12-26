//! The native methods of `Snapper`. Settings and views are numbers from their `to_bits`.

use std::time::Duration;

use jni::{
    Env, EnvUnowned,
    errors::{Result, ThrowRuntimeExAndDefault},
    objects::{JClass, JIntArray, JString},
    sys::{jboolean, jfloat, jint},
};

use crate::{
    Grid, Line, Point, Rotation, Settings, Style, Template, View, align, card, draw, icon,
    panel::{self, Place, Pointer},
    preview::{self, Event, Finished, Options},
    region,
};

/**************************************************************************************************/

/// What `tap` returns if it did not hit anything.
const NOTHING: jint = -1;

/**************************************************************************************************/

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_linesnap_Snapper_start<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
) -> jint {
    preview::start()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_linesnap_Snapper_set<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
    session: jint,
    settings: jint,
    template: jint,
    thickness: jint,
    view: jint,
    is_toolbar_right: jboolean,
    is_busy: jboolean,
) {
    let settings = to_settings(settings);

    let options = settings.is_on().then(|| Options {
        settings,
        template: to_template(template),
        thickness: thickness.into(),
        view: to_view(view),
        is_toolbar_right,
        is_busy,
    });

    preview::set(session, options);
}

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
            Some(Event::Fill(at)) => return ints(env, &[at.x as jint, at.y as jint]),
            Some(Event::Near) => return ints(env, &[]),
            None => return Ok(JIntArray::default()),
        };

        delays.sort();
        let micros = |at: Option<&Duration>| at.map_or(0, |delay| delay.as_micros() as jint);
        let ends = line.iter().flat_map(|p| [p.x, p.y]).map(|at| at.round() as jint);
        let (median, most) = (micros(delays.get(delays.len() / 2)), micros(delays.last()));
        let timing = [median, most, delays.len() as jint];
        let values: Vec<_> = [id].into_iter().chain(ends).chain(timing).collect();

        ints(env, &values)
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_linesnap_Snapper_added<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
    id: jint,
    is_added: jboolean,
) {
    preview::added(id, is_added);
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_linesnap_Snapper_stop<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
    session: jint,
) {
    preview::stop(session);
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_linesnap_Snapper_describe<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    settings: jint,
) -> JString<'local> {
    env.with_env(|env| JString::from_str(env, format!("{:?}", to_settings(settings))))
        .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_linesnap_Snapper_shade<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
    settings: jint,
) -> jint {
    to_settings(settings).fill.map_or(NOTHING, |fill| fill.shade().into())
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_linesnap_Snapper_isClosed<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
    x: jint,
    y: jint,
    template: jint,
    view: jint,
) -> jboolean {
    let at = Point { x: x.into(), y: y.into() };

    // Without the display, a fill can still be undone.
    region::is_closed(at, to_template(template), to_view(view)).unwrap_or(true)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_linesnap_Snapper_hasLines<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
    settings: jint,
) -> jboolean {
    to_settings(settings).has_lines()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_linesnap_Snapper_isOn<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
    settings: jint,
) -> jboolean {
    to_settings(settings).is_on()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_linesnap_Snapper_align<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    before: JIntArray<'local>,
    after: JIntArray<'local>,
    settings: jint,
    template: jint,
    view: jint,
) -> JIntArray<'local> {
    env.with_env(|env| -> Result<_> {
        let (before, after) = (lines(env, &before)?, lines(env, &after)?);
        let (width, height) = to_view(view).page_size();
        let grid = |divisions| Grid::new(to_template(template), width, height, divisions);

        let way = grid(to_settings(settings).divisions)
            .zip(grid(2))
            .and_then(|(grid, half)| align(&before, &after, &grid, &half));

        way.map_or(Ok(JIntArray::default()), |way| points(env, &[way]))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_linesnap_Snapper_turnOff<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
    settings: jint,
) -> jint {
    to_int(Settings {
        divisions: 0,
        fill: None,
        ..to_settings(settings)
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_linesnap_Snapper_hideInk<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
) {
    card::hide();
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_linesnap_Snapper_icon<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    settings: jint,
) -> JIntArray<'local> {
    env.with_env(|env| ints(env, &icon(to_settings(settings)).to_argb()))
        .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_linesnap_Snapper_toCanvas<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    x: jint,
    y: jint,
    view: jint,
) -> JIntArray<'local> {
    let at = Point { x: x.into(), y: y.into() };

    env.with_env(|env| points(env, &[to_view(view).to_canvas(at)]))
        .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_linesnap_Snapper_toPage<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    x: jint,
    y: jint,
    view: jint,
) -> JIntArray<'local> {
    env.with_env(|env| {
        let view = to_view(view);
        points(env, &[view.to_page(view.rotation.turn_upright(x, y))])
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_linesnap_Snapper_view<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
    rotation: jint,
    mode: jint,
    x: jint,
    y: jint,
) -> jint {
    let [mode, x, y] = [mode, x, y].map(|n| n.max(0) as u32);
    View::new(to_rotation(rotation), mode, (x, y)).to_bits() as jint
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_linesnap_Snapper_isRight<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
    x: jint,
    y: jint,
    rotation: jint,
) -> jboolean {
    let rotation = to_rotation(rotation);
    let (width, _) = rotation.size();
    rotation.turn_upright(x, y).x > f64::from(width) / 2.0
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_linesnap_Snapper_panel<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    settings: jint,
) -> JIntArray<'local> {
    env.with_env(|env| {
        let settings = to_settings(settings);
        card::prepare(settings);
        ints(env, &panel::draw(settings).to_argb())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_linesnap_Snapper_panelWidth<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
) -> jint {
    panel::WIDTH as jint
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_linesnap_Snapper_place<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    x: jint,
    y: jint,
    rotation: jint,
) -> JIntArray<'local> {
    env.with_env(|env| {
        let rotation = to_rotation(rotation);
        let (width, height) = rotation.size();
        let (width, height) = (f64::from(width), f64::from(height));

        let button = if x < 0 {
            Point { x: 0.0, y: height / 2.0 }
        } else {
            rotation.turn_upright(x, y)
        };

        let place = panel::place(button.x, button.y, width, height);
        let (left, top) = (place.left as jint, place.top as jint);
        let Pointer { is_right, y } = place.pointer;

        ints(env, &[left, top, is_right.into(), y as jint])
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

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

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_linesnap_Snapper_showInk<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    settings: jint,
    place: JIntArray<'local>,
    rotation: jint,
) {
    env.with_env(|env| -> Result<_> {
        let mut values = [0; 4];
        place.get_region(env, 0, &mut values)?;
        let [left, top, is_right, y] = values;

        let place = Place {
            left: left.into(),
            top: top.into(),
            pointer: Pointer { is_right: is_right != 0, y: y.into() },
        };

        card::show(to_settings(settings), place, to_rotation(rotation));
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_linesnap_Snapper_tap<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
    x: jfloat,
    y: jfloat,
    settings: jint,
) -> jint {
    let chosen = panel::tap(x.into(), y.into(), to_settings(settings));
    chosen.map_or(NOTHING, to_int)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_linesnap_Snapper_template<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    name: JString<'local>,
) -> jint {
    env.with_env(|env| -> Result<_> { Ok(Template::from_name(&name.try_to_string(env)?) as jint) })
        .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_linesnap_Snapper_draw<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    line: JIntArray<'local>,
    settings: jint,
    template: jint,
    thickness: jint,
) -> JIntArray<'local> {
    env.with_env(|env| -> Result<_> {
        let style = to_settings(settings).style;

        if style == Style::Solid {
            return Ok(JIntArray::default());
        }

        let mut ends = [0; 4];
        line.get_region(env, 0, &mut ends)?;
        let [ax, ay, bx, by] = ends.map(f64::from);
        let line = [Point { x: ax, y: ay }, Point { x: bx, y: by }];

        points(
            env,
            &draw(line, style, thickness.into(), to_template(template)),
        )
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/**************************************************************************************************/

fn ints<'local>(env: &mut Env<'local>, values: &[jint]) -> Result<JIntArray<'local>> {
    let array = env.new_int_array(values.len())?;
    array.set_region(env, 0, values)?;
    Ok(array)
}

/// Undoes `points`, for lines.
fn lines(env: &mut Env, array: &JIntArray) -> Result<Vec<Line>> {
    let mut values = vec![0; array.len(env)?];
    array.get_region(env, 0, &mut values)?;
    let point = |x: jint, y: jint| Point { x: x.into(), y: y.into() };

    let (lines, _) = values.as_chunks();
    Ok(lines.iter().map(|&[ax, ay, bx, by]| [point(ax, ay), point(bx, by)]).collect())
}

/// An array of x, y, x, y…
fn points<'local>(env: &mut Env<'local>, points: &[Point]) -> Result<JIntArray<'local>> {
    let values: Vec<_> =
        points.iter().flat_map(|p| [p.x, p.y]).map(|at| at.round() as jint).collect();

    ints(env, &values)
}

fn to_int(settings: Settings) -> jint { settings.to_bits() as jint }

fn to_rotation(quarters: jint) -> Rotation { Rotation::new(quarters.max(0) as u32) }

fn to_settings(number: jint) -> Settings { Settings::from_bits(number as u32) }

fn to_view(number: jint) -> View { View::from_bits(number as u32) }

fn to_template(number: jint) -> Template {
    Template::ALL.get(number as usize).copied().unwrap_or_default()
}

/**************************************************************************************************/
