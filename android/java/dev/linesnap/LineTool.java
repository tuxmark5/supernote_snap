package dev.linesnap;

import android.app.ActivityManager;
import android.content.ComponentName;
import android.content.Context;
import android.graphics.Point;
import android.os.Handler;
import android.os.Looper;
import android.os.Process;
import android.util.Log;
import android.view.Display;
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
    /** How long to wait after an error, in milliseconds. */
    private static final int RETRY_INTERVAL = 5000;

    interface Listener {
        /** The pen touches the page; to call `setPen` in time. */
        void onStart();

        /** Has to call `Snapper.added` with the id. */
        void onLine(int id, int[] line, PenInfo pen);
    }

    private final Context context;
    private final Display display;
    private final Listener listener;
    private final Runnable watch = this::watch;
    private final Handler mainThread = new Handler(Looper.getMainLooper());
    private final int session = Snapper.start();
    private int divisions;
    private int style;
    private boolean isBusy;
    private boolean isInNote;
    private boolean isToolbarRight;
    private PenInfo pen = new PenInfo();

    LineTool(Context context, Listener listener) {
        this.context = context;
        this.listener = listener;
        display = ((WindowManager) context.getSystemService(Context.WINDOW_SERVICE))
                .getDefaultDisplay();
        pen.type = 10;
        pen.width = 400;
        // Opens nothing until there are settings to draw lines with.
        Thread follower = new Thread(this::follow, TAG + "-pen");
        follower.setDaemon(true);
        follower.start();
    }

    void set(int divisions, int style, Point button) {
        this.divisions = divisions;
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
        if (divisions != 0 && isInNote) {
            listener.onStart();
        }
    }

    void stop() {
        divisions = 0;
        mainThread.removeCallbacks(watch);
        Snapper.stop(session);
        HandWriteClient.getInstance().sendWritable(true);
    }

    private void update() {
        Snapper.set(session, isInNote ? divisions : 0, style, Math.max(pen.width, MIN_THICKNESS),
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
                    mainThread.post(this::updateWritable);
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

    /** Allows other apps to be written in, and notices when the display was turned. */
    private void watch() {
        boolean wasInNote = isInNote;
        isInNote = isNoteInFront();
        update();
        // Not each time: other apps block the pen too.
        if (isInNote != wasInNote) {
            Log.i(TAG, "in note: " + isInNote);
            updateWritable();
        }
        mainThread.postDelayed(watch, WATCH_INTERVAL);
    }
}
