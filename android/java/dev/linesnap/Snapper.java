package dev.linesnap;

/**
 * The part in Rust. Settings are into how many parts to divide the cells of the grid, or 0 for off, and the
 * style: 0 is solid, 1 dashed, 2 dotted and 3 double.
 */
final class Snapper {
    /** The width and height of `icon`. */
    static final int ICON_SIZE = 48;

    static {
        System.loadLibrary("supernote_snap");
    }

    private Snapper() {}

    /**
     * Takes a stroke as x, y, x, y… and the size of the page. Returns the ends of the line in the same form,
     * or null.
     */
    static native int[] snap(int[] stroke, int width, int height, int divisions);

    /** The path of a single thin stroke that draws such a line in a style other than solid. */
    static native int[] draw(int[] line, int style, int thickness);

    static native int panelWidth();

    /**
     * Where to open the panel for a button that was tapped at x and y of the upright screen, or -1 if that is
     * not known. Takes the rotation of the display and its size as rotated. Returns the left of the panel, its
     * top, 1 if the button is to the right of it, and how far down on it the pointer to the button is.
     */
    static native int[] place(
            int x, int y, int rotation, int screenWidth, int screenHeight);

    /** The pixels of the panel to choose settings with, with empty space at both sides for the pointer. */
    static native int[] panel(int divisions, int style);

    /** The pixels of that space at one side, as tall as the panel; takes the last two values of `place`. */
    static native int[] pointer(int isRight, int y);

    /** The divisions and style after a tap on the panel, or null. */
    static native int[] tap(float x, float y, int divisions, int style);

    /** The pixels of the icon for the toolbar. */
    static native int[] icon(int divisions, int style);
}
