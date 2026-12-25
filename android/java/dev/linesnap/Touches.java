package dev.linesnap;

import android.graphics.Point;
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

    private static final class Touch {
        /** On the upright screen, however it is turned. */
        Point point;
        long time;
    }

    private final Touch pen = new Touch();
    private final Touch finger = new Touch();

    /** Takes the data of a `motion_event`. Returns whether the pen just came down. */
    synchronized boolean add(ReadableMap motion) {
        // Other fingers may be on the screen already.
        int action = motion.getInt("action") & MotionEvent.ACTION_MASK;
        if (action == MotionEvent.ACTION_MOVE) {
            return false;
        }
        ReadableMap pointer = motion.getArray("pointers").getMap(motion.getInt("actionIndex"));
        boolean isPen = pointer.getInt("toolType") == MotionEvent.TOOL_TYPE_STYLUS;
        Touch touch = isPen ? pen : finger;
        touch.point = new Point((int) pointer.getDouble("x"), (int) pointer.getDouble("y"));
        touch.time = SystemClock.uptimeMillis();
        return isPen && action == MotionEvent.ACTION_DOWN;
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
