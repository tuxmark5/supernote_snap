package dev.linesnap;

import android.graphics.Point;
import android.graphics.Rect;
import android.util.Log;
import java.util.Arrays;

/** Keeps the lines of a selection on the grid when the user moves it. Not for the main thread. */
final class Selection {
    /** How far lines may be outside of the selection that they belong to, in pixels. */
    private static final int MARGIN = 20;
    /** How far from a selection the pen may be to drag it, or one of its handles, in pixels. */
    private static final int REACH = 60;
    /** How far off the host may report lines that were moved, in pixels. */
    private static final int ERROR = 2;
    /**
     * How often to look whether the note app has moved the selection, and for how long, in
     * milliseconds.
     */
    private static final int MOVE_INTERVAL = 20;
    private static final int MOVE_TIME = 300;

    private final Host host;
    /** As first seen, or `null` if nothing is selected. Of a copy, this is the original. */
    private Host.Lasso first;
    /** How far from the original a copy was pasted, which the host does not tell. */
    private Point pasted;
    /** Where it is now. */
    private Rect place;
    /** How far it was moved by `move`, or `null`. */
    private Point snapped;
    /** Whether it may be anywhere, or of another size. It stays where the user puts it then. */
    private boolean isLost;
    /** The last one seen, and whether that began at the selection. */
    private Touches.Stroke stroke;
    private boolean isReached;

    Selection(Host host) {
        this.host = host;
    }

    void forget() {
        first = null;
    }

    /**
     * Has to be called some time after the pen was lifted; more than once does no harm. Takes the
     * rotation of the display and the last stroke of the pen. The note app pastes after a tap, and
     * takes longer strokes for a new selection.
     */
    void update(int settings, int rotation, Touches.Stroke stroke) throws Exception {
        Point pen = toPoint(Snapper.toScreen(stroke.start.x, stroke.start.y, rotation));
        Host.Lasso now = host.readLasso();
        if (now == null) {
            first = null;
            return;
        }
        if (first == null || !now.bounds.equals(first.bounds)
                || now.lines.length != first.lines.length) {
            this.stroke = stroke;
            isReached = true;
            begin(now, settings, rotation, pen, stroke.isTap());
            return;
        }
        if (stroke != this.stroke) {
            this.stroke = stroke;
            isReached = isNear(place, pen);
        }
        // It takes more to drag it.
        if (stroke.isTap()) {
            return;
        }
        if (!isReached && Arrays.equals(now.lines, first.lines)) {
            // The same lines were selected again.
            isReached = true;
            begin(now, settings, rotation, pen, false);
            return;
        }
        // Strokes elsewhere end the selection. While the note app then changes the page, it reports
        // lines as moved twice as far.
        isLost |= !isReached;
        if (isLost) {
            return;
        }
        Point way = plus(pasted, wayTo(now));
        place = moved(way);
        // Nothing to do for one that was only selected.
        if (snapped == null && way.equals(0, 0)) {
            return;
        }
        Point wanted = align(now.lines, settings, rotation);
        if (wanted == null) {
            isLost = true;
            return;
        }
        // Each time refreshes the screen.
        int error = wanted.equals(snapped) ? ERROR : 0;
        if (Math.abs(wanted.x - way.x) > error || Math.abs(wanted.y - way.y) > error) {
            move(wanted);
            Log.i(Plugin.TAG, "moved the selection by " + wanted + " instead of " + way);
        }
    }

    private void begin(Host.Lasso now, int settings, int rotation, Point pen, boolean isPasted)
            throws Exception {
        first = now;
        pasted = new Point();
        place = now.bounds;
        snapped = null;
        isLost = !isUsable(now);
        if (isLost && now.lines.length > 0) {
            Log.i(Plugin.TAG, "cannot tell where the selection is: " + now);
        }
        if (!isLost && isPasted) {
            placeCopy(settings, rotation, pen);
        }
    }

    /** Puts a copy that was just pasted on the grid, and finds out where it was. */
    private void placeCopy(int settings, int rotation, Point pen) throws Exception {
        // The note app centers it on the pen, more or less.
        Point way = new Point(pen.x - place.centerX(), pen.y - place.centerY());
        pasted = way;
        Point wanted = align(first.lines, settings, rotation);
        if (wanted == null) {
            isLost = true;
            return;
        }
        // To a place known for sure, unlike where it was. The way there tells that.
        move(wanted);
        Host.Lasso now = first;
        for (int time = 0; time < MOVE_TIME && Arrays.equals(now.lines, first.lines);
                time += MOVE_INTERVAL) {
            Thread.sleep(MOVE_INTERVAL);
            now = host.readLasso();
            if (now == null || now.lines.length != first.lines.length) {
                first = null;
                return;
            }
        }
        Point moved = wayTo(now);
        pasted = new Point(wanted.x - moved.x, wanted.y - moved.y);
        Log.i(Plugin.TAG, "pasted at " + pasted + " from the original, estimated " + way
                + ", moved to " + wanted);
        if (Math.hypot(pasted.x - way.x, pasted.y - way.y) > REACH) {
            // The tap was on something else, such as the menu.
            Log.i(Plugin.TAG, "not pasted after all");
            move(pasted);
            snapped = null;
        }
    }

    /**
     * How far to move it from where it was first, or `null` if it did not just move. Takes the
     * lines as the host has them, which is without `pasted`.
     */
    private Point align(int[] lines, int settings, int rotation) throws Exception {
        int[] placed = lines.clone();
        for (int i = 0; i < placed.length; i += 2) {
            placed[i] += pasted.x;
            placed[i + 1] += pasted.y;
        }
        int template = Snapper.template(host.readTemplate());
        int[] way = Snapper.align(first.lines, placed, settings, template, rotation);
        return way == null ? null : toPoint(way);
    }

    private void move(Point way) throws Exception {
        snapped = way;
        place = moved(way);
        host.moveLasso(place);
    }

    /** How far the lines are from where they were first. */
    private Point wayTo(Host.Lasso now) {
        return new Point(now.lines[0] - first.lines[0], now.lines[1] - first.lines[1]);
    }

    private Rect moved(Point way) {
        Rect bounds = new Rect(first.bounds);
        bounds.offset(way.x, way.y);
        return bounds;
    }

    private static Point toPoint(int[] position) {
        return new Point(position[0], position[1]);
    }

    private static Point plus(Point a, Point b) {
        return new Point(a.x + b.x, a.y + b.y);
    }

    private static boolean isNear(Rect place, Point pen) {
        Rect around = new Rect(place);
        around.inset(-REACH, -REACH);
        return around.contains(pen.x, pen.y);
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
