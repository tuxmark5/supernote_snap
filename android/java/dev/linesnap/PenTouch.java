package dev.linesnap;

import android.app.Instrumentation;
import android.os.SystemClock;
import android.util.Log;
import android.view.InputDevice;
import android.view.MotionEvent;

/** Pretends to touch the screen with the pen. */
final class PenTouch {
    private PenTouch() {}

    /**
     * Touches the app in front, but cancels that at once. Calls back once that app has dealt with
     * it.
     */
    static void sendCancelled(int x, int y, Runnable onDone) {
        long begin = SystemClock.uptimeMillis();
        // It waits for the app.
        Thread sender = new Thread(() -> {
            try {
                Instrumentation instrumentation = new Instrumentation();
                for (int action : new int[] {MotionEvent.ACTION_DOWN, MotionEvent.ACTION_CANCEL}) {
                    MotionEvent event = newEvent(begin, action, x, y);
                    instrumentation.sendPointerSync(event);
                    event.recycle();
                }
                Log.i(Plugin.TAG, "touched the note");
            } catch (RuntimeException error) {
                Log.e(Plugin.TAG, "cannot touch the note", error);
            }
            onDone.run();
        }, Plugin.TAG + "-touch");
        sender.start();
    }

    private static MotionEvent newEvent(long downTime, int action, int x, int y) {
        MotionEvent.PointerProperties pointer = new MotionEvent.PointerProperties();
        pointer.id = 0;
        pointer.toolType = MotionEvent.TOOL_TYPE_STYLUS;
        MotionEvent.PointerCoords position = new MotionEvent.PointerCoords();
        position.x = x;
        position.y = y;
        return MotionEvent.obtain(downTime, SystemClock.uptimeMillis(), action, 1,
                new MotionEvent.PointerProperties[] {pointer},
                new MotionEvent.PointerCoords[] {position}, 0, 0, 1, 1, 0, 0,
                InputDevice.SOURCE_STYLUS, 0);
    }
}
