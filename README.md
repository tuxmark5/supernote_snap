# supernote_snap

A plugin for Supernote tablets that turns hand-drawn lines into exactly horizontal or vertical ones,
which start and end where the lines of the template's grid cross. Written in Rust with a bit of Java,
without React Native code.

## Use

Tap *Line Snap* to turn it on or off; its icon is inverted while it is on. It starts out under *Plugins*:
to have it on the toolbar itself, add it there with *Customize Toolbar*.

While it is on, a stroke that is nearly
straight and nearly horizontal or vertical snaps once the pen is lifted; anything else stays as drawn.
The page needs a template with a solid grid, like the 5 mm or 10 mm one.

## Build

`scripts/build.nu` makes `target/plugin/supernote_snap.snplg`; with `--install` it also installs that on
the tablet connected with adb. It needs an Android SDK and NDK, a JDK and `cargo ndk`, but neither Gradle
nor npm. For adb, turn on Settings > Security & Privacy > Sideloading.

To install it by hand, copy it to `MyStyle` (`--push` does) and use Settings > Apps > Plugins > Add
Plugin.

Tested on a Nomad with Chauvet `E103.2612031001`.
