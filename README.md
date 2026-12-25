# supernote_snap

A plugin for the Supernote Nomad that turns hand-drawn lines into exactly horizontal or vertical ones,
aligned with the 5 mm grid template. Written in Rust with a bit of Java, without React Native code.

## Use

*Line Snap* opens a small panel next to the button; its icon shows what is in use. The upper row has the grid:

1. off
2. grid: lines start and end where the lines of the template cross
3. half grid: also halfway between them, in the middle of cells

The lower row has the style of the lines: solid, dashed, dotted or double. Lines of any style are a single
element, so the eraser for whole strokes removes them with one touch. Up close, a few faint specks show in
the gaps.

It starts out under *Plugins*: to have it on the toolbar itself, add it there with *Customize Toolbar*.

While it is on, a stroke that is nearly straight and nearly horizontal or vertical snaps once the pen is
lifted; anything else stays as drawn. Dashes and dots keep their places on the
grid whatever the width of the pen. The positions are those of the 5 mm template, whatever template the
page has.

## Build

`scripts/build.nu` makes `target/plugin/supernote_snap.snplg`; with `--install` it also installs that on
the tablet connected with adb. It needs an Android SDK and NDK, a JDK and `cargo ndk`, but neither Gradle
nor npm. For adb, turn on Settings > Security & Privacy > Sideloading.

To install it by hand, copy it to `MyStyle` (`--push` does) and use Settings > Apps > Plugins > Add
Plugin.

Tested on a Nomad with Chauvet `E103.2612031001`.
