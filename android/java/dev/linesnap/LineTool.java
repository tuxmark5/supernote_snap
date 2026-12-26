package dev.linesnap;

import android.app.ActivityManager;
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
import android.view.WindowManager;
import com.ratta.supernote.eventlibrary.HandWriteClient;
import com.ratta.supernote.plugincommon.data.common.PenInfo;
import java.util.List;
import java.util.function.IntSupplier;

/**
 * Draws lines in place of the note app while snapping is on: keeps the pen from writing and lets
 * `Snapper` follow it, then reports the line. Belongs to the main thread.
 */
final class LineTool {
    private static final String NOTE_ACTIVITY = "NoteInsidePagesActivity";
    /** How often to check whether the note is still in front, in milliseconds. */
    private static final int WATCH_INTERVAL = 1000;
    /**
     * The same while something else is in front, to be done with `touchNote` before the pen comes.
     */
    private static final int RETURN_INTERVAL = 250;
    /** How long to wait after an error, in milliseconds. */
    private static final int RETRY_INTERVAL = 5000;
    /**
     * When to call `touchNote` after the note came back, in milliseconds: it ignores that while it
     * loads.
     */
    private static final int[] TOUCH_TIMES = {100, 400, 800, 1300, 2000, 3000};
    /** How often to ask for the template while the pen is near, in milliseconds. */
    private static final int PAGE_INTERVAL = 200;
    /** A pen that was away for longer comes near anew, in milliseconds. */
    private static final int AWAY_TIME = 500;

    interface Listener {
        /** The pen touches the page; to call `setPen` in time. */
        void onStart();

        /** The pen is close, maybe to another page than before; to call `setTemplate`. */
        void onNear();

        /** Has to call `Snapper.added` afterwards. */
        void onLine(Line line, int template, PenInfo pen);

        /** A tap on a place of the page to fill. */
        void onFill(int x, int y, int template);

        /** The screen turned, and the toolbar with it. */
        void onTurn();
    }

    private final Context context;
    private final Display display;
    private final Listener listener;
    /** Which part of the page is on the screen, for `Snapper`. */
    private final IntSupplier view;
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
    private int settings = Snapper.OFF;
    private int template;
    private boolean isBusy;
    private boolean isPenSelected = true;
    private boolean isInNote;
    private boolean isToolbarRight;
    /** Whether the pen has not touched the note since it came back. */
    private boolean isUntouched;
    /** When the pen was last seen, in milliseconds. */
    private long penTime;
    /** When the template was last asked for, in milliseconds. */
    private long pageTime;
    private PenInfo pen = new PenInfo();

    LineTool(Context context, IntSupplier view, Listener listener) {
        this.context = context;
        this.view = view;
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
        Thread follower = new Thread(this::follow, Plugin.TAG + "-pen");
        follower.setDaemon(true);
        follower.start();
    }

    /** Takes where the button is on the upright screen, if that is known. */
    void set(int settings, Point button) {
        this.settings = settings;
        if (button != null) {
            isToolbarRight = Snapper.isRight(button.x, button.y, display.getRotation());
        }
        mainThread.removeCallbacks(watch);
        if (!Snapper.isOn(settings)) {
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

    /** Takes what `Snapper.template` returned for the open page. */
    void setTemplate(int template) {
        if (template != this.template) {
            this.template = template;
            update();
        }
    }

    /** Has to be called when the page was moved, or another one is open. */
    void updateView() {
        update();
    }

    /** Whether the note app would write, rather than erase or select. */
    void setPenSelected(boolean isPenSelected) {
        this.isPenSelected = isPenSelected;
        update();
        if (Snapper.isOn(settings)) {
            updateWritable();
        }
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
        HandWriteClient.getInstance().sendWritable(!isActive());
    }

    void onPenDown() {
        isUntouched = false;
        mainThread.removeCallbacks(touchNote);
        if (isActive()) {
            listener.onStart();
        }
    }

    void stop() {
        settings = Snapper.OFF;
        mainThread.removeCallbacks(watch);
        mainThread.removeCallbacks(touchNote);
        context.unregisterReceiver(screenOn);
        displays.unregisterDisplayListener(rotated);
        Snapper.stop(session);
        HandWriteClient.getInstance().sendWritable(true);
    }

    /** Whether the pen draws lines. */
    private boolean isActive() {
        return isInNote && isPenSelected && Snapper.isOn(settings);
    }

    private void update() {
        Snapper.set(session, isInNote && isPenSelected ? settings : Snapper.OFF, template,
                Line.thickness(pen), view.getAsInt(), isToolbarRight, isBusy);
    }

    /** Runs on a thread of its own. */
    private void follow() {
        // The note app is busy just when lines have to be repaired. Threads started from here get
        // this too.
        Process.setThreadPriority(Process.THREAD_PRIORITY_URGENT_DISPLAY);
        while (true) {
            try {
                int[] result = Snapper.nextEvent(session);
                if (result == null) {
                    return;
                }
                if (result.length == 0) {
                    mainThread.post(this::onPenNear);
                } else if (result.length == 2) {
                    mainThread.post(() -> onFill(result[0], result[1]));
                } else {
                    Line line = new Line(result);
                    mainThread.post(() -> onLine(line));
                }
            } catch (RuntimeException error) {
                Log.e(Plugin.TAG, "cannot follow the pen", error);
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
        if (now - pageTime >= PAGE_INTERVAL) {
            pageTime = now;
            listener.onNear();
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
     * On the first touch of a pen after it came back, the note app allows the pen to write. That
     * would leave a dot, and the note app would then draw only that anew, but not the line. So this
     * is that touch, without any effect as it is cancelled. Nothing tells whether the note app
     * noticed it, hence several of them.
     */
    private void touchNote() {
        if (!isUntouched || !Snapper.isOn(settings) || !isPenSelected || isBusy
                || !isNoteInFront()) {
            return;
        }
        Point screen = new Point();
        display.getRealSize(screen);
        PenTouch.sendCancelled(screen.x / 2, screen.y / 2,
                () -> mainThread.post(this::updateWritable));
    }

    private void onLine(Line line) {
        Log.i(Plugin.TAG, "preview: " + line.timing);
        // The last check may be a second old.
        if (Snapper.isOn(settings) && isNoteInFront()) {
            listener.onLine(line, template, pen);
        } else {
            Snapper.added(line.id, false);
        }
    }

    private void onFill(int x, int y) {
        if (Snapper.isOn(settings) && isNoteInFront()) {
            listener.onFill(x, y, template);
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
            Log.i(Plugin.TAG, "in note: " + isInNote);
            updateWritable();
            if (isInNote) {
                onResume();
            }
        }
        mainThread.postDelayed(watch, isInNote ? WATCH_INTERVAL : RETURN_INTERVAL);
    }
}
