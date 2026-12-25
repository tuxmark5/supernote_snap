# supernote_snap

A Supernote plugin that draws lines on the grid of the template. Follow `STYLE.md`. The user wants no
JS and as much as sensible in Rust.

## Layout

- `src/`: the Rust part. `grid.rs` has the positions of the 5 mm template, `snap.rs` decides what a
  stroke becomes, `style.rs` makes the strokes of the other styles, `panel.rs` draws the popover and the
  icon (with `canvas.rs`) and decides what a tap does, `android.rs` has the native methods of `Snapper.java`.
- `android/java/`: `Plugin.java` talks to the plugin host, `LineTool.java` takes the pen while snapping is on,
  `Popover.java` is the window for the panel, `SnapModule.java` starts and stops it.
- `android/stubs/`: signatures of the host's classes, only to compile against.
- `android/installer/`: an app that `build.nu --install` puts on the tablet for a moment. It asks
  `PluginSettingService` of the host to install the plugin, as the settings do.
- `android/bundle.js`: React Native does not start without a bundle; this is the least it accepts.
- `PluginConfig.json`: read by the tablet. Never change `pluginID`; raise `versionCode` and
  `versionName` (with `Cargo.toml`) for a release.

## How it works

The host runs each plugin as a React Native instance in its own process, apart from the note app.
React Native creates `SnapModule`, whose `initialize` stands in for `PluginManager.init()` of
`sn-plugin-lib`. The host passes events to `PluginModule.sendData2RN`, so `Plugin.Events` overrides that
and hands itself to the host. Requests go to `HostCommonAPI`, what the JS API calls too.

- These classes are internal: check them after a firmware update. `sn-plugin-lib` on npm has the source
  of most.
- `SDK_VERSION` decides on the units of coordinates: pixels of the page after 0.1.65.
- `modifyButton` does not make the note app redraw the button. Registering it again with another icon path
  does, but the toolbar then still reads the old path (`createMergedConfig`); see `showButton`.
- The host is killed and starts again when a plugin is reinstalled; that is not a crash. The note app then
  opens the note again from its file and loses unsaved changes by plugins, hence `saveNote`.
- The calls that change page elements (`batchUpdatePageElements` and so on) clear the undo history of the
  note app. `insertGeometry` does not, and takes 0.2-0.6 s.

## Lines

`LineTool` blocks the pen with `HandWriteClient.sendWritable(false)`, follows it by `motion_event` (every
35 ms or so) and shows the snapped line in a window that lets touches through. It checks every second that a
note is in front, as the block holds for all apps.

- Replacing strokes after the note app drew them does not work out. Plugins can only delete with the undo
  history intact by lasso, which selects strokes if they are inside as a whole but geometries as soon as
  they touch the area, so it takes crossing lines along. Nor can plugins trigger undo.
- Plugins cannot tell whether an eraser is selected (`getPenInfo` has the last pen), so dragging one draws.
- The note app allows the pen again at times, hence `updateWritable`. The log then says "the pen was not
  blocked".
- The preview uses `EINK_SHOW_MODE_A2` and redraws only what changed; the mode of the system lags far
  behind the pen. Never use mode 6 (FA2): it showed the grid in black for a moment and left ghosts
  that took many full refreshes to go away.

## Styles

The note app draws every stroke without gaps: it ignores `flagDraw`, joins distant points and makes its own
outlines (outlines that a plugin passes only confuse the eraser). Pressure only makes strokes thinner. But
the marker (pen type 11) leaves a dot every 3.74 pixels, which at thickness 100 are mere specks. `style.rs`
therefore goes over each bar until it is black and crosses gaps once.

- Dashes as separate elements do not work out: plugins hear about the eraser for areas (pen type 16) but
  not about the one for whole strokes, so they could not remove the rest.
- A line takes about 30-85 KB in the note, dotted ones the most.

## Popover

Opening it takes about 10 ms, as the panel is drawn beforehand. What is left is the e-ink refresh, and the
note app reloading its page 130 ms after any press of a plugin's button.

A plain overlay window, like the dialogs of the host. `HandWriteClient.sendWritable(false)` keeps the pen
from writing below it, so it must be undone whenever the window closes. Button events have no position,
so `motion_event` keeps the last touch; the plugin uses it for nothing else. The host reads those from the
touch screen itself, always as if upright (it never calls `setScreenAngle`), so `adb shell input tap` does
not cause any and the popover then opens at the middle of the left edge. If the host crashes, the note app may drop the button from the toolbar; the user has
to add it again.

## Icons

`assets/icon_off.png`, for the list of plugins, is made from the SVG next to it: `magick -background none
-density 384 icon_off.svg -resize 48x48 icon_off.png`. `panel.rs` draws those for the toolbar, which shows
them at their own size, 48 pixels.

## Checks

`cargo fmt --check`, `cargo clippy --all-targets`, `cargo test`, then `scripts/build.nu --install`.

- `adb logcat -s line-snap` tells what happened to each stroke.
- The tablet's templates are in `/vendor/etc/notestyle`: 4 bytes of length, then Ratta's run-length
  encoding.
