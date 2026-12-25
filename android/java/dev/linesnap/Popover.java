package dev.linesnap;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Point;
import android.graphics.PixelFormat;
import android.os.SystemClock;
import android.util.Log;
import android.view.Display;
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
        /** What `Snapper.tap` returned. */
        void onChoice(int[] settings);

        /** The pen may write again if nothing else is against it. */
        void onClose();
    }

    private final WindowManager windows;
    private final Listener listener;
    private final int divisions;
    private final boolean isFree;
    private final boolean isTapping;
    private final int style;
    private final int[] place;
    private final Bitmap panel;
    private final Bitmap pointer;
    private boolean isOpen;
    private long closedOutside = Long.MIN_VALUE / 2;

    /** Takes a while, so better not when the user already waits. */
    static Bitmap drawPanel(int divisions, boolean isFree, boolean isTapping, int style) {
        return toBitmap(Snapper.panel(divisions, isFree, isTapping, style), Snapper.panelWidth());
    }

    /** Opens next to where the button was tapped, if that is known. The panel must be for the settings. */
    Popover(Context context, Point tap, Bitmap panel, int divisions, boolean isFree, boolean isTapping, int style, Listener listener) {
        super(context);
        windows = (WindowManager) context.getSystemService(Context.WINDOW_SERVICE);
        this.divisions = divisions;
        this.isFree = isFree;
        this.isTapping = isTapping;
        this.style = style;
        this.listener = listener;
        Point screen = new Point();
        Display display = windows.getDefaultDisplay();
        display.getRealSize(screen);
        place = Snapper.place(tap == null ? -1 : tap.x, tap == null ? -1 : tap.y,
                display.getRotation(), screen.x, screen.y);
        this.panel = panel;
        int[] pixels = Snapper.pointer(place[2], place[3]);
        pointer = toBitmap(pixels, pixels.length / panel.getHeight());
    }

    private static Bitmap toBitmap(int[] pixels, int width) {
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
     * Whether it was open when the button that is reported now was tapped. That tap already closed it, like
     * any other outside of it.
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
                // The host already did when it stopped the plugin. Must not take the host down: the note app
                // would drop the button from the toolbar.
                Log.i("line-snap", "the popover was gone");
            }
        }
    }

    @Override
    protected void onDraw(Canvas canvas) {
        canvas.drawBitmap(panel, 0, 0, null);
        canvas.drawBitmap(pointer, place[2] == 0 ? 0 : panel.getWidth() - pointer.getWidth(), 0, null);
    }

    @Override
    public boolean onTouchEvent(MotionEvent event) {
        if (event.getActionMasked() == MotionEvent.ACTION_OUTSIDE) {
            closedOutside = SystemClock.uptimeMillis();
            close();
        } else if (event.getActionMasked() == MotionEvent.ACTION_UP) {
            int[] settings = Snapper.tap(event.getX(), event.getY(), divisions, isFree, isTapping, style);
            if (settings != null) {
                close();
                listener.onChoice(settings);
            }
        }
        return true;
    }
}
