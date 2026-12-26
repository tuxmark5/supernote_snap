package dev.linesnap;

/**
 * The part in Rust. All settings that the user can choose are a single number, which only Rust
 * understands.
 */
final class Snapper {
    /** The settings to begin with, with everything off. */
    static final int OFF = 0;
    /** What `tap` returns if it hit nothing, and `shade` if nothing is to be filled. */
    static final int NOTHING = -1;
    /** The width and height of `icon`. */
    static final int ICON_SIZE = 48;

    static {
        System.loadLibrary("supernote_snap");
    }

    private Snapper() {}

    /** Begins a session of drawing lines, for the other calls; an earlier one ends. */
    static native int start();

    /**
     * Lets the pen draw lines, or not if the settings are off. Takes the template of the page, the
     * thickness in the units of notes and the `view`. Busy means that the pen is needed for
     * something else.
     */
    static native void set(int session, int settings, int template, int thickness, int view,
            boolean isToolbarRight, boolean isBusy);

    /**
     * Waits until the pen has drawn a line, showing it meanwhile. Returns what `Line` takes: a
     * number for `added`, the ends on the page as x, y, x, y, then how long changes took to show,
     * in microseconds: the median, the most, and how many there were. Or nothing at all when the
     * pen comes close, for the note app to be kept from writing. Only x and y are a tap on
     * something to fill. Null once the session is over; throws if the pen or the display are not
     * available.
     */
    static native int[] nextEvent(int session);

    /** Has to follow each line, so that its preview can go. False if the note does not get it. */
    static native void added(int id, boolean isAdded);

    static native void stop(int session);

    /** For the log. */
    static native String describe(int settings);

    /** What to fill with, as a color of the note app, or `NOTHING`. */
    static native int shade(int settings);

    /**
     * Whether something is drawn all around a point of the screen. The note app would fill all of
     * the page otherwise. Takes 0.05 s or so.
     */
    static native boolean isClosed(int x, int y, int template, int view);

    /** Whether the pen draws lines or fills shapes, rather than write. */
    static native boolean isOn(int settings);

    /** Whether the grid is on, for lines and for selections that the user moves. */
    static native boolean hasLines(int settings);

    /**
     * How far to move a selection from where it was to have its lines on the grid, as x and y,
     * given where the user moved it. Null if it was not just moved. Takes the ends of its lines
     * before and after as x, y, x, y for each, and the `view`.
     */
    static native int[] align(int[] before, int[] after, int settings, int template, int view);

    /** The same settings, but off. */
    static native int turnOff(int settings);

    /** Takes away what `showInk` shows. Has to be called before the window closes. */
    static native void hideInk();

    /** The pixels of the icon for the toolbar. */
    static native int[] icon(int settings);

    /**
     * Which part of the page is on the screen, as a number that only Rust understands. Takes the
     * rotation of the display and what the note app says about its view.
     */
    static native int view(int rotation, int mode, int x, int y);

    /**
     * Where a position of the screen is on all of the page as shown, in pixels of the screen, as x
     * and y.
     */
    static native int[] toCanvas(int x, int y, int view);

    /** Where a position of the upright screen is on the page, as x and y. */
    static native int[] toPage(int x, int y, int view);

    /** Whether a position of the upright screen is in the right half of the screen as turned. */
    static native boolean isRight(int x, int y, int rotation);

    /**
     * The pixels of the panel to choose settings with, with empty space at both sides for the
     * pointer.
     */
    static native int[] panel(int settings);

    static native int panelWidth();

    /**
     * Where to open the panel for a button that was tapped at x and y of the upright screen, or -1
     * if that is not known. Takes the rotation of the display. Returns the left of the panel, its
     * top, 1 if the button is to the right of it, and how far down on it the pointer to the button
     * is.
     */
    static native int[] place(int x, int y, int rotation);

    /**
     * The pixels of the space at one side, as tall as the panel; takes the last two values of
     * `place`.
     */
    static native int[] pointer(int isRight, int y);

    /**
     * Shows the panel at once, until the window that opens there is on the display too. Takes the
     * result of `place` and the rotation of the display.
     */
    static native void showInk(int settings, int[] place, int rotation);

    /** The settings after a tap on the panel, or `NOTHING`. */
    static native int tap(float x, float y, int settings);

    /** What lines snap to on a page whose template has that name, for `set` and `draw`. */
    static native int template(String name);

    /** The path of a single thin stroke that draws such a line, or null if the style is solid. */
    static native int[] draw(int[] line, int settings, int template, int thickness);
}
