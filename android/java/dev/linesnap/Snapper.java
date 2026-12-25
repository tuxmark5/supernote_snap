package dev.linesnap;

/** The part in Rust. */
final class Snapper {
    static {
        System.loadLibrary("supernote_snap");
    }

    private Snapper() {}

    /**
     * Takes a stroke as x, y, x, y…, the size of the page and into how many parts to divide the cells of
     * the grid. Returns the ends of the line in the same form, or null.
     */
    static native int[] snap(int[] stroke, int width, int height, int divisions);
}
