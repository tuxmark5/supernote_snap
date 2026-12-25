package dev.linesnap;

/** The part in Rust. */
final class Snapper {
    static {
        System.loadLibrary("supernote_snap");
    }

    private Snapper() {}

    /** Takes the grid from a PNG of the template; returns its size, or null if there is none. */
    static native String loadGrid(String path);

    /** Takes a stroke as x, y, x, y…; returns the ends of the line in the same form, or null. */
    static native int[] snap(int[] stroke);
}
