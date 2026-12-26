# supernote_snap

*SnapSnap*, a plugin for the Supernote Nomad that draws straight lines between points of the 5 mm grid
template, the 5 mm dots or an isometric one. Written in Rust with a bit of Java, without React Native code.

## Use

*SnapSnap* opens a small panel next to the button; its icon shows what is in use. The upper row has
the grid:

1. off
2. grid: lines start and end where the lines of the template cross
3. half grid: also halfway between them, in the middle of cells

Right of those are two switches that go with either grid:

- any direction: lines join any two points. Without it they are exactly horizontal or vertical.
- taps: tap where a line begins, then where it ends. A dot shows the first point; it goes after 10
  seconds, or with a second tap on it. The line shows while the pen still touches the second point,
  and follows it. Dragging works as well.

The middle row has the style of the lines: solid, dashed, dotted or double. Lines of any style are a
single element, so the eraser for whole strokes removes them with one touch. Up close, a faint thin
line shows in the gaps, unless a line of the template covers it.

The lower row fills shapes, with white, light gray, dark gray or black: tap inside one with the pen.
That is one step to undo. Anything drawn all around counts, whatever the style of its lines, and a
tap with another shade changes it. Taps outside of closed shapes do nothing. No lines are drawn
meanwhile; choosing something in the other rows, or the same shade again, goes back to them.

It starts out under *Plugins*: to have it on the toolbar itself, add it there with *Customize
Toolbar*.

While the grid is on, the pen draws lines only: a preview shows the line between the nearest points
of the grid, and lifting the pen adds it to the page, as one step to undo. Strokes that are too
short, or (unless any direction is on) too far from horizontal and vertical, add nothing. The
erasers do not work either: turn it off to erase or write. Dashes and dots keep their places on the
grid whatever the width of the pen. The positions are those of the 5 mm template, on pages with
other templates too, except for the 5 mm dots and the isometric ones, which have their own.

## Isometric template

`templates/` has templates for landscape pages: triangles with sides of 5 mm. Copy them to `MyStyle`
on the tablet. `isometric_5mm_black.png` looks best there.

On pages that have one of them, lines snap to it: upright or along its slanted lines, to the corners
of the triangles, with the half grid also to the middles of their sides. Horizontal lines take *any
direction*. The names have to stay, as that is how pages are recognized.

## Build

`scripts/build.nu` makes `target/plugin/supernote_snap.snplg`; with `--install` it also installs
that on the tablet connected with adb. It needs an Android SDK and NDK, a JDK and `cargo ndk`, but
neither Gradle nor npm. For adb, turn on Settings > Security & Privacy > Sideloading.

To install it by hand, copy it to `MyStyle` (`--push` does) and use Settings > Apps > Plugins > Add
Plugin.

Tested on a Nomad with Chauvet `E103.2612031001`.
