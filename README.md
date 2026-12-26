# supernote_snap

*SnapSnap*, a plugin for the Supernote Nomad that draws straight lines between points of the 5 mm
grid template, the 5 mm dots or an isometric one. Written in Rust with a bit of Java, without React
Native code.

<img src="docs/panel.png" width="600" alt="A floor plan of snapped lines and fills, with the panel open">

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

While the grid is on, selections of the lasso stay on it too: lines that you move go to the grid
when you lift the pen, and copies as soon as you paste them. They move by whole cells, or by halves
with the half grid. Undo takes back the whole move. Handwriting only follows along with selected
lines. Resized or turned selections and those without lines stay where you put them.

<img src="docs/selection.png" width="350" alt="A drawing selected with the lasso">

While the grid is on, the pen draws lines only: a preview shows the line between the nearest points
of the grid, and lifting the pen adds it to the page, as one step to undo. Strokes that are too
short, or (unless any direction is on) too far from horizontal and vertical, add nothing. Erasers
and the lasso work as usual. To write, turn it off. Dashes and dots keep their places on the grid
whatever the width of the pen. The positions are those of the 5 mm template, on pages with other
templates too, except for the 5 mm dots and the isometric ones, which have their own.

All of this also works on pages that are not turned like the screen, which the note app shows larger
and with a scroll bar.

## Isometric template

<img src="docs/isometric.png" width="400" alt="Stairs drawn on the isometric template">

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

## License

[MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), whichever you prefer.
