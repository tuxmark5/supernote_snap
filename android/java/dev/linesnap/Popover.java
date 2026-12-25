package dev.linesnap;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.PixelFormat;
import android.graphics.Point;
import android.os.SystemClock;
import android.util.Log;
import android.view.Gravity;
import android.view.MotionEvent;
import android.view.View;
import android.view.WindowManager;
import com.ratta.supernote.eventlibrary.HandWriteClient;

/** The window with the panel that Rust draws. Only for the main thread. */
final class Popover extends View {
    /** What the host's own dialogs use, `TYPE_PHONE`. */
    private static final int WINDOW_TYPE = 2002;
    /** How long the note app may take to report a tap on the button, in milliseconds. */
    private static final int BUTTON_DELAY = 700;

    interface Listener {
        void onChoice(int settings);

        /** The pen may write again if nothing else is against it. */
        void onClose();
    }

    private final WindowManager windows;
    private final Listener listener;
    private final int settings;
    private final int[] place;
    private final Bitmap panel;
    private final Bitmap pointer;
    private boolean isOpen;
    private long closedOutside = Long.MIN_VALUE / 2;

    /** Takes a while, so better not when the user already waits. */
    static Bitmap drawPanel(int settings) {
        return toBitmap(Snapper.panel(settings), Snapper.panelWidth());
    }

    /**
     * Opens next to where the button was tapped, if that is known. The panel must be for the
     * settings.
     */
    Popover(Context context, Point tap, Bitmap panel, int settings, Listener listener) {
        super(context);
        windows = (WindowManager) context.getSystemService(Context.WINDOW_SERVICE);
        this.settings = settings;
        this.listener = listener;
        place = Snapper.place(tap == null ? -1 : tap.x, tap == null ? -1 : tap.y,
                windows.getDefaultDisplay().getRotation());
        this.panel = panel;
        int[] pixels = Snapper.pointer(place[2], place[3]);
        pointer = toBitmap(pixels, pixels.length / panel.getHeight());
    }

    static Bitmap toBitmap(int[] pixels, int width) {
        return Bitmap.createBitmap(pixels, width, pixels.length / width, Bitmap.Config.ARGB_8888);
    }

    void open() {
        WindowManager.LayoutParams window = new WindowManager.LayoutParams(
                panel.getWidth(), panel.getHeight(), WINDOW_TYPE,
                WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE
                        | WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL
                        | WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN
                        | WindowManager.LayoutParams.FLAG_WATCH_OUTSIDE_TOUCH,
                PixelFormat.TRANSLUCENT);
        window.gravity = Gravity.LEFT | Gravity.TOP;
        window.x = place[0];
        window.y = place[1];
        windows.addView(this, window);
        isOpen = true;
        // Otherwise the pen writes on the page below.
        HandWriteClient.getInstance().sendWritable(false);
    }

    /**
     * Whether it was open when the button that is reported now was tapped. That tap already closed
     * it, like any other outside of it.
     */
    boolean wasOpen() {
        return isOpen || SystemClock.uptimeMillis() - closedOutside < BUTTON_DELAY;
    }

    void close() {
        if (isOpen) {
            isOpen = false;
            listener.onClose();
            try {
                windows.removeViewImmediate(this);
            } catch (IllegalArgumentException error) {
                // The host already did when it stopped the plugin. Must not take the host down: the
                // note app would drop the button from the toolbar.
                Log.i(Plugin.TAG, "the popover was gone");
            }
        }
    }

    @Override
    protected void onDraw(Canvas canvas) {
        canvas.drawBitmap(panel, 0, 0, null);
        int side = place[2] == 0 ? 0 : panel.getWidth() - pointer.getWidth();
        canvas.drawBitmap(pointer, side, 0, null);
    }

    @Override
    public boolean onTouchEvent(MotionEvent event) {
        if (event.getActionMasked() == MotionEvent.ACTION_OUTSIDE) {
            closedOutside = SystemClock.uptimeMillis();
            close();
        } else if (event.getActionMasked() == MotionEvent.ACTION_UP) {
            int chosen = Snapper.tap(event.getX(), event.getY(), settings);
            if (chosen != Snapper.NOTHING) {
                close();
                listener.onChoice(chosen);
            }
        }
        return true;
    }
}
