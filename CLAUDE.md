# supernote_snap

A Supernote plugin that snaps strokes to the grid of the template. Follow `STYLE.md`. The user wants no
JS and as much as sensible in Rust.

## Layout

- `src/`: the Rust part. `grid.rs` finds the grid in a PNG of the template, `snap.rs` decides what a
  stroke becomes, `android.rs` has the native methods of `Snapper.java`.
- `android/java/`: `Plugin.java` talks to the plugin host, `SnapModule.java` starts and stops it.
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
- `removeTrail` empties the element, so read what is needed first.
- `batchUpdatePageElements` takes 160-210 ms, everything else about 3 ms.
- The host is killed and starts again when a plugin is reinstalled; that is not a crash. The note app then
  opens the note again from its file and loses unsaved changes by plugins, hence `saveNote`.
- A change by a plugin clears the undo history of the note app (`clearUndoRedo` in its code).

## Icons

`assets/*.png` are made from the SVGs next to them: `magick -background none -density 384 icon_on.svg
-resize 48x48 icon_on.png`. The toolbar shows them at their own size, 48 pixels.

## Checks

`cargo fmt --check`, `cargo clippy --all-targets`, `cargo test`, then `scripts/build.nu --install`.

- `cargo run --example grid template.png` prints the grid it finds.
- `adb logcat -s line-snap` tells what happened to each stroke.
- The tablet's templates are in `/vendor/etc/notestyle`: 4 bytes of length, then Ratta's run-length
  encoding.
