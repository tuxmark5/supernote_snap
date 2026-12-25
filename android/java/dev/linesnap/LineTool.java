package dev.linesnap;

import android.app.ActivityManager;
import android.content.ComponentName;
import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.PixelFormat;
import android.graphics.Point;
import android.graphics.Rect;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.util.Log;
import android.view.Display;
import android.view.Gravity;
import android.view.MotionEvent;
import android.view.View;
import android.view.WindowManager;
import com.ratta.supernote.eventlibrary.HandWriteClient;
import com.ratta.supernote.plugincommon.data.common.PenInfo;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/**
 * Draws lines in place of the note app while snapping is on: keeps the pen from writing, shows the line that a
 * stroke would become, and reports it when the pen is lifted. Belongs to the main thread.
 */
final class LineTool extends View {
    private static final String TAG = "line-snap";
    private static final int WINDOW_TYPE = 2002;
    private static final String NOTE_ACTIVITY = "NoteInsidePagesActivity";
    /** The width of the toolbar at a side of the screen. */
    private static final int TOOLBAR = 100;
    /** How often to check whether the note is still in front, in milliseconds. */
    private static final int WATCH_INTERVAL = 1000;
    /** How long the note app may take to show a line that was added, in milliseconds. */
    private static final int SETTLE_TIME = 900;

    /** `View.EINK_SHOW_MODE_A2`, a fast one. With FA2 the grid shows up in black for a moment. */
    private static final int FAST_MODE = 4;

    interface Listener {
        /** The pen touches the page; to call `setPen` in time. */
        void onStart();

        void onLine(int[] line, PenInfo pen);
    }

    private static final class Shape {
        int[] line;
        int[] bars;
        PenInfo pen;
    }

    private final WindowManager windows;
    private final Display display;
    private final Listener listener;
    private final Paint paint = new Paint();
    private final Runnable watch = this::watch;
    /** `postDelayed` of the view would wait for it to have a window. */
    private final Handler mainThread = new Handler(Looper.getMainLooper());
    private final Point screen = new Point();
    /** Lines that the note app does not show yet. */
    private final List<Shape> settling = new ArrayList<>();
    private int divisions;
    private int style;
    private boolean isShown;
    private boolean isInNote;
    private boolean isToolbarRight;
    private PenInfo pen = new PenInfo();
    private Point start;
    private Shape shape;
    /** For the log: when the event came that led to the next `onDraw`, and how long those took. */
    private long changed;
    private final List<Long> delays = new ArrayList<>();

    LineTool(Context context, Listener listener) {
        super(context);
        this.listener = listener;
        windows = (WindowManager) context.getSystemService(Context.WINDOW_SERVICE);
        display = windows.getDefaultDisplay();
        pen.type = 10;
        pen.width = 400;
        useFastMode();
    }

    void set(int divisions, int style, Point button) {
        this.divisions = divisions;
        this.style = style;
        if (button != null) {
            display.getRealSize(screen);
            isToolbarRight = turned(button).x > screen.x / 2;
        }
        start = null;
        mainThread.removeCallbacks(watch);
        if (divisions == 0) {
            hide();
        } else {
            isInNote = false;
            watch();
        }
    }

    void setPen(PenInfo pen) {
        this.pen = pen;
    }

    /** Has to be called whenever something else may have allowed the pen to write. */
    void updateWritable() {
        HandWriteClient.getInstance().sendWritable(divisions == 0 || !isInNote);
    }

    void onPen(int action, int x, int y, long time, boolean isBusy) {
        if (action == MotionEvent.ACTION_DOWN) {
            start = null;
            if (divisions == 0 || isBusy || !isNoteInFront()) {
                return;
            }
            display.getRealSize(screen);
            Point at = turned(new Point(x, y));
            if (isToolbarRight ? at.x > screen.x - TOOLBAR : at.x < TOOLBAR) {
                return;
            }
            start = at;
            shape = null;
            listener.onStart();
        } else if (start != null) {
            Point at = turned(new Point(x, y));
            int[] line = Snapper.snap(
                    new int[] {start.x, start.y, at.x, at.y}, screen.x, screen.y, divisions);
            if (!Arrays.equals(line, shape == null ? null : shape.line)) {
                Shape old = shape;
                shape = line == null ? null : shapeOf(line);
                changed = time;
                refresh(old, shape);
            }
            if (action != MotionEvent.ACTION_MOVE) {
                Shape done = shape;
                start = null;
                shape = null;
                if (done != null && action == MotionEvent.ACTION_UP) {
                    settling.add(done);
                    listener.onLine(done.line, done.pen);
                    mainThread.postDelayed(() -> {
                        settling.remove(done);
                        refresh(done, null);
                    }, SETTLE_TIME);
                }
                Log.i(TAG, "preview, from event to drawn, ms: " + delays);
                delays.clear();
            }
        }
    }

    /** Draws again where the two differ, as the screen takes longer for larger areas. */
    private void refresh(Shape old, Shape now) {
        Rect area = new Rect();
        if (old != null && now != null && old.line[0] == now.line[0] && old.line[1] == now.line[1]
                && (old.line[2] == now.line[2] || old.line[3] == now.line[3])) {
            // Only its end moved.
            add(area, old.line[2], old.line[3], old.pen);
            add(area, now.line[2], now.line[3], now.pen);
        } else {
            for (Shape shape : new Shape[] {old, now}) {
                if (shape != null) {
                    add(area, shape.line[0], shape.line[1], shape.pen);
                    add(area, shape.line[2], shape.line[3], shape.pen);
                }
            }
        }
        invalidate(area);
    }

    private static void add(Rect area, int x, int y, PenInfo pen) {
        // Enough for both halves of a double line.
        int space = pen.width / 50 + 6;
        area.union(new Rect(x - space, y - space, x + space, y + space));
    }

    /** The system picks a slow mode of high quality by itself. Its API is not in the SDK. */
    private void useFastMode() {
        try {
            View.class.getMethod("setEinkUpdateMode", int.class).invoke(this, FAST_MODE);
        } catch (ReflectiveOperationException error) {
            Log.e(TAG, "no fast mode", error);
        }
    }

    private Shape shapeOf(int[] line) {
        Shape shape = new Shape();
        shape.line = line;
        shape.pen = pen;
        shape.bars = Snapper.bars(line, style, Math.max(pen.width, 100));
        return shape;
    }

    private Point turned(Point at) {
        int[] turned = Snapper.turn(at.x, at.y, display.getRotation(), screen.x, screen.y);
        return new Point(turned[0], turned[1]);
    }

    private boolean isNoteInFront() {
        ActivityManager activities =
                (ActivityManager) getContext().getSystemService(Context.ACTIVITY_SERVICE);
        List<ActivityManager.RunningTaskInfo> tasks = activities.getRunningTasks(1);
        ComponentName top = tasks.isEmpty() ? null : tasks.get(0).topActivity;
        return top != null && top.getClassName().endsWith(NOTE_ACTIVITY);
    }

    /** Allows other apps to be written in. */
    private void watch() {
        boolean isInNote = isNoteInFront();
        if (isInNote != this.isInNote) {
            this.isInNote = isInNote;
            Log.i(TAG, "in note: " + isInNote);
            if (isInNote) {
                show();
            } else {
                hide();
            }
        }
        mainThread.postDelayed(watch, WATCH_INTERVAL);
    }

    private void show() {
        updateWritable();
        if (isShown) {
            return;
        }
        WindowManager.LayoutParams window = new WindowManager.LayoutParams(
                WindowManager.LayoutParams.MATCH_PARENT, WindowManager.LayoutParams.MATCH_PARENT,
                WINDOW_TYPE,
                WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE
                        | WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE
                        | WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN
                        | WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS,
                PixelFormat.TRANSLUCENT);
        window.gravity = Gravity.LEFT | Gravity.TOP;
        windows.addView(this, window);
        isShown = true;
    }

    private void hide() {
        HandWriteClient.getInstance().sendWritable(true);
        if (isShown) {
            isShown = false;
            try {
                windows.removeViewImmediate(this);
            } catch (IllegalArgumentException error) {
                Log.i(TAG, "the preview was gone");
            }
        }
    }

    void stop() {
        divisions = 0;
        mainThread.removeCallbacks(watch);
        hide();
    }

    @Override
    protected void onDraw(Canvas canvas) {
        for (Shape shape : settling) {
            draw(canvas, shape);
        }
        if (shape != null) {
            draw(canvas, shape);
        }
        if (changed != 0) {
            delays.add(SystemClock.uptimeMillis() - changed);
            changed = 0;
        }
    }

    private void draw(Canvas canvas, Shape shape) {
        int gray = shape.pen.color & 0xff;
        paint.setColor(Color.rgb(gray, gray, gray));
        if (shape.bars.length == 0) {
            paint.setStrokeCap(Paint.Cap.ROUND);
            paint.setStrokeWidth(Math.max(shape.pen.width / 100f, 1));
            canvas.drawLine(shape.line[0], shape.line[1], shape.line[2], shape.line[3], paint);
        }
        for (int i = 0; i < shape.bars.length; i += 4) {
            canvas.drawRect(shape.bars[i], shape.bars[i + 1], shape.bars[i + 2],
                    shape.bars[i + 3], paint);
        }
    }
}
