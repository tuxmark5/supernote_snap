package dev.linesnap;

/**
 * The part in Rust. Settings are into how many parts to divide the cells of the grid, or 0 for off, whether
 * lines may go in any direction, whether taps on two points make a line, and the style: 0 is solid, 1 dashed, 2 dotted and 3 double.
 */
final class Snapper {
    /** The width and height of `icon`. */
    static final int ICON_SIZE = 48;

    static {
        System.loadLibrary("supernote_snap");
    }

    private Snapper() {}

    /** Begins a session of drawing lines, for the other calls; an earlier one ends. */
    static native int start();

    static native void stop(int session);

    /**
     * Lets the pen draw lines, or not with 0 divisions. Takes the thickness in the units of notes and the
     * rotation of the display. Busy means that the pen is needed for something else.
     */
    static native void set(int session, int divisions, boolean isFree, boolean isTapping, int style, int thickness, int rotation,
            boolean isToolbarRight, boolean isBusy);

    /**
     * Waits until the pen has drawn a line, showing it meanwhile. Returns its ends as x, y, x, y, then how
     * long changes took to show, in microseconds: the median, the most, how many there were, and a number for `added`. Or nothing at
     * all when the pen comes close, for the note app to be kept from writing. Null once the session is over;
     * throws if the pen or the display are not available.
     */
    static native int[] nextEvent(int session);

    /** Has to follow each line, so that its preview can go. False if the note does not get it. */
    static native void added(int id, boolean isAdded);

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
    static native int[] panel(int divisions, boolean isFree, boolean isTapping, int style);

    /** The pixels of that space at one side, as tall as the panel; takes the last two values of `place`. */
    static native int[] pointer(int isRight, int y);

    /** The divisions, 1 if lines may go in any direction, 1 if taps make lines, and the style after a tap on the panel, or null. */
    static native int[] tap(float x, float y, int divisions, boolean isFree, boolean isTapping, int style);

    /** The pixels of the icon for the toolbar. */
    static native int[] icon(int divisions, boolean isFree, boolean isTapping, int style);
}
