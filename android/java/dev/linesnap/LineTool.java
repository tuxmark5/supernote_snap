package dev.linesnap;

import android.app.ActivityManager;
import android.app.Instrumentation;
import android.content.BroadcastReceiver;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.graphics.Point;
import android.hardware.display.DisplayManager;
import android.os.Handler;
import android.os.Looper;
import android.os.Process;
import android.os.SystemClock;
import android.util.Log;
import android.view.Display;
import android.view.InputDevice;
import android.view.MotionEvent;
import android.view.WindowManager;
import com.ratta.supernote.eventlibrary.HandWriteClient;
import com.ratta.supernote.plugincommon.data.common.PenInfo;
import java.util.Arrays;
import java.util.List;

/**
 * Draws lines in place of the note app while snapping is on: keeps the pen from writing and lets `Snapper`
 * follow it, then reports the line. Belongs to the main thread.
 */
final class LineTool {
    private static final String TAG = "line-snap";
    private static final String NOTE_ACTIVITY = "NoteInsidePagesActivity";
    private static final int MIN_THICKNESS = 100;
    /** How often to check whether the note is still in front, in milliseconds. */
    private static final int WATCH_INTERVAL = 1000;
    /** The same while something else is in front, to be done with `touchNote` before the pen comes. */
    private static final int RETURN_INTERVAL = 250;
    /** How long to wait after an error, in milliseconds. */
    private static final int RETRY_INTERVAL = 5000;
    /** When to call `touchNote` after the note came back, in milliseconds: it ignores that while it loads. */
    private static final int[] TOUCH_TIMES = {100, 400, 800, 1300, 2000, 3000};
    /** A pen that was away for longer comes near anew, in milliseconds. */
    private static final int AWAY_TIME = 500;

    interface Listener {
        /** The pen touches the page; to call `setPen` in time. */
        void onStart();

        /** Has to call `Snapper.added` with the id. */
        void onLine(int id, int[] line, PenInfo pen);

        /** The screen turned, and the toolbar with it. */
        void onTurn();
    }

    private final Context context;
    private final Display display;
    private final Listener listener;
    private final Runnable watch = this::watch;
    private final Runnable touchNote = this::touchNote;
    private final BroadcastReceiver screenOn = new BroadcastReceiver() {
        @Override
        public void onReceive(Context context, Intent intent) {
            onResume();
        }
    };
    private final Handler mainThread = new Handler(Looper.getMainLooper());
    private final int session = Snapper.start();
    private final DisplayManager displays;
    private final DisplayManager.DisplayListener rotated = new DisplayManager.DisplayListener() {
        @Override
        public void onDisplayAdded(int id) {}

        @Override
        public void onDisplayRemoved(int id) {}

        @Override
        public void onDisplayChanged(int id) {
            // A note may open before the screen turns. Lines would end up outside of the page.
            update();
            if (display.getRotation() != rotation) {
                rotation = display.getRotation();
                listener.onTurn();
            }
        }
    };
    private int rotation;
    private int divisions;
    private boolean isFree;
    private boolean isTapping;
    private int style;
    private boolean isBusy;
    private boolean isInNote;
    private boolean isToolbarRight;
    /** Whether the pen has not touched the note since it came back. */
    private boolean isUntouched;
    /** When the pen was last seen, in milliseconds. */
    private long penTime;
    private PenInfo pen = new PenInfo();

    LineTool(Context context, Listener listener) {
        this.context = context;
        this.listener = listener;
        display = ((WindowManager) context.getSystemService(Context.WINDOW_SERVICE))
                .getDefaultDisplay();
        rotation = display.getRotation();
        pen.type = 10;
        pen.width = 400;
        displays = (DisplayManager) context.getSystemService(Context.DISPLAY_SERVICE);
        displays.registerDisplayListener(rotated, mainThread);
        context.registerReceiver(screenOn, new IntentFilter(Intent.ACTION_SCREEN_ON));
        // Opens nothing until there are settings to draw lines with.
        Thread follower = new Thread(this::follow, TAG + "-pen");
        follower.setDaemon(true);
        follower.start();
    }

    void set(int divisions, boolean isFree, boolean isTapping, int style, Point button) {
        this.divisions = divisions;
        this.isFree = isFree;
        this.isTapping = isTapping;
        this.style = style;
        if (button != null) {
            // That is a position on the upright screen.
            Point screen = new Point();
            display.getRealSize(screen);
            boolean isUpright = screen.x < screen.y;
            int width = isUpright ? screen.x : screen.y;
            int height = isUpright ? screen.y : screen.x;
            switch (display.getRotation()) {
                case 0: isToolbarRight = button.x > width / 2; break;
                case 1: isToolbarRight = button.y > height / 2; break;
                case 2: isToolbarRight = button.x < width / 2; break;
                default: isToolbarRight = button.y < height / 2; break;
            }
        }
        mainThread.removeCallbacks(watch);
        if (divisions == 0) {
            isInNote = false;
            update();
            updateWritable();
        } else {
            watch();
        }
    }

    void setPen(PenInfo pen) {
        this.pen = pen;
        update();
    }

    /** Whether something else is open that takes the pen. */
    void setBusy(boolean isBusy) {
        this.isBusy = isBusy;
        update();
        if (!isBusy) {
            updateWritable();
        }
    }

    /** Has to be called whenever something else may have allowed the pen to write. */
    void updateWritable() {
        HandWriteClient.getInstance().sendWritable(divisions == 0 || !isInNote);
    }

    void onPenDown() {
        isUntouched = false;
        mainThread.removeCallbacks(touchNote);
        if (divisions != 0 && isInNote) {
            listener.onStart();
        }
    }

    void stop() {
        divisions = 0;
        mainThread.removeCallbacks(watch);
        mainThread.removeCallbacks(touchNote);
        context.unregisterReceiver(screenOn);
        displays.unregisterDisplayListener(rotated);
        Snapper.stop(session);
        HandWriteClient.getInstance().sendWritable(true);
    }

    private void update() {
        Snapper.set(session, isInNote ? divisions : 0, isFree, isTapping, style, Math.max(pen.width, MIN_THICKNESS),
                display.getRotation(), isToolbarRight, isBusy);
    }

    /** Runs on a thread of its own. */
    private void follow() {
        // The note app is busy just when lines have to be repaired. Threads started from here get this too.
        Process.setThreadPriority(Process.THREAD_PRIORITY_URGENT_DISPLAY);
        while (true) {
            try {
                int[] result = Snapper.nextEvent(session);
                if (result == null) {
                    return;
                }
                if (result.length == 0) {
                    mainThread.post(this::onPenNear);
                } else {
                    mainThread.post(() -> onLine(result));
                }
            } catch (RuntimeException error) {
                Log.e(TAG, "cannot follow the pen", error);
                try {
                    Thread.sleep(RETRY_INTERVAL);
                } catch (InterruptedException interrupted) {
                    return;
                }
            }
        }
    }

    private void onPenNear() {
        long now = SystemClock.uptimeMillis();
        boolean isNew = now - penTime > AWAY_TIME;
        penTime = now;
        updateWritable();
        if (isNew) {
            touchNote();
        }
    }

    /** The note may just have come back. */
    private void onResume() {
        isUntouched = true;
        mainThread.removeCallbacks(touchNote);
        for (int time : TOUCH_TIMES) {
            mainThread.postDelayed(touchNote, time);
        }
    }

    /**
     * On the first touch of a pen after it came back, the note app allows the pen to write. That would leave a
     * dot, and the note app would then draw only that anew, but not the line. So this is that touch, without any
     * effect as it is cancelled. Nothing tells whether the note app noticed it, hence several of them.
     */
    private void touchNote() {
        if (!isUntouched || divisions == 0 || isBusy || !isNoteInFront()) {
            return;
        }
        long now = SystemClock.uptimeMillis();
        Point screen = new Point();
        display.getRealSize(screen);
        // It waits for the note app.
        Thread sender = new Thread(() -> {
            try {
                Instrumentation instrumentation = new Instrumentation();
                for (int action : new int[] {MotionEvent.ACTION_DOWN, MotionEvent.ACTION_CANCEL}) {
                    MotionEvent event = penEvent(now, action, screen.x / 2, screen.y / 2);
                    instrumentation.sendPointerSync(event);
                    event.recycle();
                }
                Log.i(TAG, "touched the note");
            } catch (RuntimeException error) {
                Log.e(TAG, "cannot touch the note", error);
            }
            mainThread.post(this::updateWritable);
        }, TAG + "-touch");
        sender.start();
    }

    private static MotionEvent penEvent(long downTime, int action, int x, int y) {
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

    private void onLine(int[] result) {
        Log.i(TAG, "preview: " + result[6] + " changes, shown after " + result[4]
                + " us, at most " + result[5]);
        // The last check may be a second old.
        if (divisions != 0 && isNoteInFront()) {
            listener.onLine(result[7], Arrays.copyOf(result, 4), pen);
        } else {
            Snapper.added(result[7], false);
        }
    }

    private boolean isNoteInFront() {
        ActivityManager activities =
                (ActivityManager) context.getSystemService(Context.ACTIVITY_SERVICE);
        List<ActivityManager.RunningTaskInfo> tasks = activities.getRunningTasks(1);
        ComponentName top = tasks.isEmpty() ? null : tasks.get(0).topActivity;
        return top != null && top.getClassName().endsWith(NOTE_ACTIVITY);
    }

    /** Allows other apps to be written in. */
    private void watch() {
        boolean wasInNote = isInNote;
        isInNote = isNoteInFront();
        update();
        // Not each time: other apps block the pen too.
        if (isInNote != wasInNote) {
            Log.i(TAG, "in note: " + isInNote);
            updateWritable();
            if (isInNote) {
                onResume();
            }
        }
        mainThread.postDelayed(watch, isInNote ? WATCH_INTERVAL : RETURN_INTERVAL);
    }
}
