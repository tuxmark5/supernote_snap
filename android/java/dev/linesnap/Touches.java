package dev.linesnap;

import android.graphics.Point;
import android.graphics.Rect;
import android.os.SystemClock;
import android.view.MotionEvent;
import com.facebook.react.bridge.ReadableMap;

/**
 * Where the screen was last touched, as button events do not say where the button is. For any
 * thread.
 */
final class Touches {
    /**
     * How old a touch may be to be the tap on the button, which the note app may report late;
     * milliseconds.
     */
    private static final int TAP_AGE = 1500;
    /**
     * By how much a hand may touch the screen later than the pen that it holds, in milliseconds.
     */
    private static final int HAND_DELAY = 500;

    /**
     * How far the pen goes at most for the note app to take a stroke of the lasso for a tap, in
     * pixels.
     */
    private static final int TAP_SIZE = 30;

    enum Event { PEN_DOWN, PEN_UP, OTHER }

    private static final class Touch {
        /** On the upright screen, however it is turned. */
        Point point;
        long time;
    }

    private final Touch pen = new Touch();
    /** Around all of the stroke. */
    private final Rect stroke = new Rect();
    private final Touch finger = new Touch();

    /** Takes the data of a `motion_event`. */
    synchronized Event add(ReadableMap motion) {
        // Other fingers may be on the screen already.
        int action = motion.getInt("action") & MotionEvent.ACTION_MASK;
        ReadableMap pointer = motion.getArray("pointers").getMap(motion.getInt("actionIndex"));
        boolean isPen = pointer.getInt("toolType") == MotionEvent.TOOL_TYPE_STYLUS;
        Point point = new Point((int) pointer.getDouble("x"), (int) pointer.getDouble("y"));
        if (isPen && action == MotionEvent.ACTION_DOWN) {
            stroke.set(point.x, point.y, point.x, point.y);
        } else if (isPen) {
            stroke.union(point.x, point.y);
        }
        if (action == MotionEvent.ACTION_MOVE) {
            return Event.OTHER;
        }
        Touch touch = isPen ? pen : finger;
        touch.point = point;
        touch.time = SystemClock.uptimeMillis();
        if (!isPen) {
            return Event.OTHER;
        }
        return action == MotionEvent.ACTION_DOWN ? Event.PEN_DOWN : Event.PEN_UP;
    }

    /** Whether the last stroke of the pen hardly moved. */
    synchronized boolean isPenTap() {
        return stroke.width() <= TAP_SIZE && stroke.height() <= TAP_SIZE;
    }

    /**
     * Where the button was just tapped, or `null`. Buttons react when the pen or finger is lifted.
     */
    synchronized Point findTap() {
        boolean isPen = pen.point != null && pen.time > finger.time - HAND_DELAY;
        Touch touch = isPen ? pen : finger;
        return SystemClock.uptimeMillis() - touch.time < TAP_AGE ? touch.point : null;
    }
}
