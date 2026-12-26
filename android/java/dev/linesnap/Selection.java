package dev.linesnap;

import android.graphics.Rect;
import android.util.Log;
import java.util.Arrays;

/** Keeps the lines of a selection on the grid when the user moves it. Not for the main thread. */
final class Selection {
    /** How far lines may be outside of the selection that they belong to. */
    private static final int MARGIN = 20;
    /** How far off the host may report lines that were moved, in pixels. */
    private static final int ERROR = 2;

    private final Host host;
    /** As first seen, or `null` if nothing is selected. */
    private Host.Lasso first;
    /** Whether it was pasted, rather than selected on the page. */
    private boolean isPasted;
    /** How far it was moved from there by `moveLasso`, or `null`. */
    private int[] snapped;

    Selection(Host host) {
        this.host = host;
    }

    void forget() {
        first = null;
    }

    /**
     * Has to be called some time after the pen was lifted; more than once does no harm. Takes the
     * rotation of the display and whether that was only a tap. The note app pastes after one, and
     * takes longer strokes for a new selection.
     */
    void update(int settings, int rotation, boolean isTap) throws Exception {
        Host.Lasso now = host.readLasso();
        if (now == null) {
            first = null;
            return;
        }
        if (first == null || !now.bounds.equals(first.bounds)
                || now.lines.length != first.lines.length) {
            first = now;
            isPasted = isTap;
            snapped = null;
            if (!isUsable(now)) {
                Log.i(Plugin.TAG, "cannot tell where the selection is: " + now);
            }
        } else if (isTap) {
            // May have ended the selection. While the note app then changes the page, it reports
            // lines as moved twice as far.
            return;
        }
        boolean isMoved = !Arrays.equals(first.lines, now.lines);
        if (!isUsable(first) || !isMoved && !isPasted) {
            return;
        }
        int template = Snapper.template(host.readTemplate());
        int[] way = Snapper.align(first.lines, now.lines, settings, template, rotation);
        if (way == null) {
            return;
        }
        int x = now.lines[0] - first.lines[0];
        int y = now.lines[1] - first.lines[1];
        // Each time refreshes the screen.
        int error = Arrays.equals(way, snapped) ? ERROR : 0;
        if (Math.abs(way[0] - x) <= error && Math.abs(way[1] - y) <= error) {
            return;
        }
        snapped = way;
        Rect bounds = new Rect(first.bounds);
        bounds.offset(way[0], way[1]);
        host.moveLasso(bounds);
        Log.i(Plugin.TAG, "moved the selection by " + way[0] + ", " + way[1] + " instead of "
                + x + ", " + y);
    }

    /** The host has the bounds from before any move, but the lines as they are now. */
    private static boolean isUsable(Host.Lasso lasso) {
        Rect bounds = new Rect(lasso.bounds);
        bounds.inset(-MARGIN, -MARGIN);
        for (int i = 0; i < lasso.lines.length; i += 2) {
            if (!bounds.contains(lasso.lines[i], lasso.lines[i + 1])) {
                return false;
            }
        }
        return lasso.lines.length > 0;
    }
}
