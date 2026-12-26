# supernote_snap

*SnapSnap*, a Supernote plugin that draws lines on the grid of the template. Follow `STYLE.md`.
The user wants no JS and as much as sensible in Rust.

## Layout

- `src/`: the Rust part.
  - `template.rs` has the kinds of templates, `grid.rs` their points and directions, `snap.rs`
    decides what a stroke becomes, `style.rs` makes the strokes of the other styles.
  - `selection.rs` decides where a selection goes that the user moved.
  - `fill.rs` has the shades to fill shapes with, `region.rs` tells whether a shape is closed.
  - `settings.rs` is what the user can choose, `panel.rs` the popover to choose it with, `icon.rs`
    the pictures on it and in the toolbar, all drawn with `canvas.rs`.
  - `preview/` shows the line while the pen draws: `session.rs` is what Java calls, `follower.rs`
    follows the pen, `stroke.rs` turns a stroke into pixels (with `raster.rs`), `overlay.rs` keeps
    those on the display until the note app has the line (`settling.rs`). `replay.rs` draws by
    itself in test builds.
  - `card.rs` shows the panel in the ink until its window is there.
  - `rotation.rs` converts between the panel, the screen as turned, and touches; `view.rs` between
    the screen and the page.
  - `android.rs` has the native methods of `Snapper.java`.
- `android/java/`: `Plugin.java` has the settings and connects the rest. `Host.java` is the API of
  the plugin host, `LineTool.java` runs the preview while snapping is on, `Line.java` is a finished
  line, `ToolbarButton.java` the button, `Popover.java` the window for the panel, `Touches.java`
  knows where the button was tapped, `Selection.java` moves what the lasso has selected,
  `NoteLog.java` knows which tool is selected and which part
  of the page shows, `PenTouch.java` fakes a touch, `SnapModule.java`
  starts and stops it all.
- `android/stubs/`: signatures of the host's classes, only to compile against.
- `android/installer/`: an app that `build.nu --install` puts on the tablet for a moment. It asks
  `PluginSettingService` of the host to install the plugin, as the settings do.
- `android/bundle.js`: React Native does not start without a bundle; this is the least it accepts.
- `PluginConfig.json`: read by the tablet. Never change `pluginID`; raise `versionCode` and
  `versionName` (with `Cargo.toml`) for a release.

## Adding a setting

Java passes settings around as a single number and asks Rust what it needs to know (`Snapper.isOn`),
so a new one only takes Rust: a field in `Settings` with its bits, a choice in `choices` of
`panel.rs` with a picture in `icon.rs`, and whatever it changes in `snap.rs` or `stroke.rs`.

## Fills

`Host.fill` has the note app do it (`fillRegionByPoint`): 20-30 ms, exactly up to the lines, one
step to undo, ignoring the template. Outside of closed shapes it fills the whole page, and plugins
cannot undo that.

- Hence `region.rs` looks first, at the page in the memory of the display (40-75 ms). It leaves out
  the pixels that the lines of the template have (`Template::has_line`) and closes gaps of up to
  some 16 pixels, as those of dashed lines only have a faint line right on the template's. A shape
  that is open by less than that still floods the page.
- `replay.rs` has patterns that draw shapes and tap into them.
- Plugins are kept from reading the fill back, and `generateLayerPreviewImage` takes 0.8 s.

## Tools

The plugin only takes the pen while a pen is selected in the note app, not an eraser or the lasso.
Plugins cannot ask for that (`getPenInfo` has the last pen). But the note app logs what it tells
`com.ratta.drawpath`, and the host runs as the system, which may read the log of all apps. So
`NoteLog` follows `logcat` for the tag `HandWriteClient`: `sendPenInfo`, `sendRegionInfo` (lasso),
`sendEraserInfo` and `sendRecognitionEraserInfo`. The other eraser messages come with any tool.
Should a firmware update change that, every tool counts as a pen, and draws lines while the grid is
on.

## Views

A page on its side opened on an upright screen, or the other way round, is shown 4/3 as large, and
the user moves it with two fingers. Lines, selections and the grid are in pixels of the page, the
pen and the ink in those of the screen; `View` converts. For Java it is a number, like settings.

- `NoteLog` has it from `sendAddressRecognitionMode: value: MODE point: Point(X, Y)`: 1000 or 2000
  (turned page) plus the angle of the screen, and how far the page was moved, in pixels of the
  screen. It is logged after each page is opened and all the time while it moves.
- `insertGeometry` and the calls for the lasso take pixels of the page, but `fillRegionByPoint`
  those of the enlarged page (`View::to_canvas`). With the wrong ones, a fill floods the page.
- Forcing the rotation with `adb shell cmd window set-user-rotation` does not turn the note app: it
  goes by the sensor.

## Moves

`Selection.java` looks at the selection 80, 250 and 700 ms after the pen was lifted and moves it
with `resizeLassoRect`, which takes some 25 ms. The note app only changes the page when the
selection ends, so that is a single step to undo.

- `getLassoRect` always has the bounds from when it was selected, `getLassoGeometries` the lines as
  they are now. Comparing the lines tells how far it was moved; without lines nothing does.
- The note app pastes when a stroke of the lasso is no larger than 30 pixels, with the copy centered
  there. Hence a new selection after a tap counts as pasted, and snaps without being moved.
- Of a copy, the host reports the bounds and lines of the original, plus how far the copy was moved
  since it was pasted, but not where that was. `resizeLassoRect` takes an absolute place though. So
  `Selection.placeCopy` moves a copy to a point of the grid near the pen, and learns the rest from
  how far the lines went. Without that, a dragged copy jumps onto the original or off the page.
- A drag begins at the selection. If the pen came down elsewhere, `Selection` leaves it alone,
  unless the lines are as at first: then they were selected again.
- While a selection ends, the lines are reported as moved twice as far. Moving it then has had no
  effect.
- `adb shell input` makes no pen touches, and the lasso reads the pen itself. A test build can
  select with `lassoElements` and drag with touches like those of `PenTouch`, but those do not reach
  `onPenEvent`, which gets what the host reads from the real pen. So pasting takes a real pen.

## Templates

`templates/isometric_5mm.py` draws the isometric ones; its cell is also in `ISOMETRIC_CELL` of
`grid.rs`. The note app takes PNGs from `MyStyle`, unchanged if they are exactly as large as the
page (1872x1404 for landscape ones).

- Nothing tells about turned pages, so `LineTool.onNear` asks for the template whenever the pen
  comes near and every 0.2 s while it stays (`Host.readTemplate`, 18 ms). A stroke that began before
  the answer snaps anew.
- Templates are known by name: `user_h_isometric_5mm_black` for that file on a landscape page,
  `style_h_5mm_dots` for the dots of the note app, which are half a cell away from its grid. Any
  other counts as the 5 mm grid. That fits the 10 mm grid, but not the engineering grid.
- Another one takes a variant of `Template` with its name and pitch, and its points and directions
  in `grid.rs`.

## How it works

The host runs each plugin as a React Native instance in its own process, apart from the note app.
React Native creates `SnapModule`, whose `initialize` stands in for `PluginManager.init()` of
`sn-plugin-lib`. The host passes events to `PluginModule.sendData2RN`, so `Host.Events` overrides
that and hands itself to the host. Requests go to `HostCommonAPI`, what the JS API calls too.

- These classes are internal: check them after a firmware update. `sn-plugin-lib` on npm has the
  source of most.
- `SDK_VERSION` decides on the units of coordinates: pixels of the page after 0.1.65.
- `modifyButton` does not make the note app redraw the button. Registering it again with another
  icon path does, but the toolbar then still reads the old path (`createMergedConfig`); see
  `ToolbarButton`.
- The host is killed and starts again when a plugin is reinstalled; that is not a crash. The note
  app then opens the note again from its file and loses unsaved changes by plugins, hence
  `saveNote`.
- The calls that change page elements (`batchUpdatePageElements` and so on) clear the undo history
  of the note app. `insertGeometry` does not, and takes 0.2-0.6 s.

## Lines

`LineTool` blocks the pen with `HandWriteClient.sendWritable(false)`. `src/preview/` reads the pen
itself (480 Hz) and draws the snapped line into the ink layer of the display, both with
`~/code/rust/supernote_ink`; its `CLAUDE.md` has how that works. Java checks every second that a
note is in front, as the block holds for all apps.

- Replacing strokes after the note app drew them does not work out. Plugins can only delete with the
  undo history intact by lasso, which selects strokes if they are inside as a whole but geometries
  as soon as they touch the area, so it takes crossing lines along. Nor can plugins trigger undo.
- The list of files is upright, so the screen turns while a note opens. With the rotation of before,
  the preview looks right but the line is added outside of the page and vanishes. Hence the
  `DisplayListener` in `LineTool`.
- The note app allows the pen again at times, such as after a change of pens or pages, hence
  `updateWritable` whenever the pen comes near (`Event::Near`). It also does so 20 ms into the first
  stroke after the note was opened or came back (`isOnResumePenDown`), which leaves a dot in the
  note even if it is blocked again soon. Hence `LineTool.touchNote` sends it cancelled touches
  beforehand; it ignores them while the note loads. If the pen is faster, blocking it while a stroke
  is new keeps it to that dot.
- The preview is black for gray pens too: how gray ink is stored is not known.

With taps on, `Follower::mark` is the first point. Its dot is shown like a stroke. Plugins are not
told when the page is turned, so it also goes after `MARK_TIME`. Pixels of the note app's line
beside its end may be missing there for a while, as the dot was erased; those are only its smooth
edges.

### Fast lines

About 0.15 s after `insertGeometry` the note app empties the ink, also under lines that are still on
their way or being drawn. All of this is needed for lines to neither blink, turn gray nor miss
parts:

- `Overlay::repair` looks for that every 2 ms and has to stay fast: 35-70 ms were too slow.
- The page is covered below the ink (`Layer::cover`), as the display may be repainted before
  `repair` runs.
- A line on the page is no sign that it was added: the display merges ink into the page for up to
  230 ms. A line only settles after `Snapper.added`, and once the page has kept it for
  `SETTLE_TIME`.
- Emptying the ink also cancels what the panel is still darkening or lightening, while its memory
  has it as done. `redo` repaints what was drawn or erased in the last 0.65 s (`Layer::redo`) each
  time. With 0.3 s, pieces of erased lines stayed on the screen at times. Lines are repainted as a
  whole until the panel was left alone for `PAINT_TIME`, or for `PAINT_LIMIT` at most.
- Erased spots are erased again for a while (`gone`). They have to leave that list once something is
  drawn there: a line drawn where the one before had jumped away from lost that part. Pattern 2 of
  `replay.rs` draws that.
- Do not turn pixels white (or dark gray) to have them darkened again: the panel sometimes carries
  that out in full, which left gaps in lines, some of them for good.
- Holding lines back until the pen rests made them blink afterwards.

`build.nu --install --replay` makes a build that draws fast lines by itself, see `replay.rs` for the
patterns: clear the page, turn snapping on, then set the property. After installing, the note page
may ignore lines and "clear page" (`isLoadNoteDateFinish false` in logcat) until it is turned there
and back. The memory of the display shows blinks, but neither gray lines nor missing parts nor
leftovers; those take a photo or a slow-motion video. Artifacts are rare: two pages without any have
proved nothing.

## Styles

The note app draws every stroke without gaps: it ignores `flagDraw`, joins distant points and makes
its own outlines (outlines that a plugin passes only confuse the eraser). Pressure only makes
strokes thinner. But the marker (pen type 11) leaves a dot every 3.74 pixels, which at thickness 100
is a faint thin line. `style.rs` therefore goes over each bar until it is black and crosses gaps
once.

- Dashes as separate elements do not work out: plugins hear about the eraser for areas (pen type 16)
  but not about the one for whole strokes, so they could not remove the rest.
- That faint line is there in all gaps, most visible on diagonals and between the lines of the
  template. Crossing gaps of diagonals in horizontal and vertical steps shows more, not less.
- `Turn` lays diagonals flat, so that all styles are made as if horizontal.
- A line takes about 30-85 KB in the note, dotted ones the most.

## Popover

It shows 26-45 ms after the pen was lifted; the popovers of the note app take 110 ms. The button
event is here after 14 ms, but a window takes 150 ms more to get onto the display. So `card.rs`
draws the panel into the ink first, right in the thread of the event, and takes it away once the
window is on the page below. `Picture` of `supernote_ink` keeps it there: the note app empties the
ink 40 and 220 ms after the tap.

- Everything for the ink is prepared beforehand for the last place of the button (`card::prepare`).
  A first tap, or one after the button has moved, takes some 40 ms more.
- The window is what gets the taps, so the ink has to go (`Snapper.hideInk`) before the window
  closes.
- All of this was measured in the memory of the display. How it looks takes a slow-motion video.

A plain overlay window, like the dialogs of the host. `HandWriteClient.sendWritable(false)` keeps
the pen from writing below it, so it must be undone whenever the window closes. Button events have
no position, so `Touches` keeps the last ones of pen and fingers. The one that counts is where the
pen or finger was lifted: the hand may touch the screen after the pen. The note app ignores presses
of more than 0.5 s, and those of a second finger. The host reads those from the touch screen itself,
always as if upright (it never calls `setScreenAngle`), so `adb shell input tap` does not cause any
and the popover then opens at the middle of the left edge. If the host crashes, the note app may
drop the button from the toolbar; the user has to add it again.

## Icons

`assets/icon_off.png`, for the list of plugins, is made from the SVG next to it: `magick -background
none -density 384 icon_off.svg -resize 48x48 icon_off.png`. `icon.rs` draws those for the toolbar,
which shows them at their own size, 48 pixels. Corner marks like those of the pens are not possible:
the note app has them only for its own buttons (`ButtonTagView`), outside of the space for the icon,
and inside it they are in the way.

## Checks

`cargo fmt --check`, `cargo clippy --all-targets`, `cargo test`, then `scripts/build.nu --install`.

- `adb logcat -s line-snap` tells what happened to each stroke.
- The tablet's templates are in `/vendor/etc/notestyle`: 4 bytes of length, then Ratta's run-length
  encoding.
