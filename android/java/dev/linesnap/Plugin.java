package dev.linesnap;

import android.graphics.Bitmap;
import android.graphics.Point;
import android.os.Handler;
import android.os.HandlerThread;
import android.os.Looper;
import android.os.SystemClock;
import android.util.Log;
import android.view.MotionEvent;
import com.facebook.react.bridge.Arguments;
import com.facebook.react.bridge.PromiseImpl;
import com.facebook.react.bridge.ReactApplicationContext;
import com.facebook.react.bridge.ReadableArray;
import com.facebook.react.bridge.ReadableMap;
import com.facebook.react.bridge.WritableArray;
import com.facebook.react.bridge.WritableMap;
import com.ratta.supernote.plugincommon.data.common.PenInfo;
import com.ratta.supernote.plugincommon.data.common.trail.Geometry;
import com.ratta.supernote.plugincommon.error.PluginException;
import com.ratta.supernote.plugincommon.response.PluginAPIResponse;
import com.ratta.supernote.pluginlib.api.HostCommonAPI;
import com.ratta.supernote.pluginlib.api.HostUIAPI;
import com.ratta.supernote.pluginlib.api.PluginButtonAPI;
import com.ratta.supernote.pluginlib.callback.PermissionRequestCallback;
import com.ratta.supernote.pluginlib.callback.RattaDialogListener;
import com.ratta.supernote.pluginlib.callback.RequestHostCallback;
import com.ratta.supernote.pluginlib.core.PluginAppAPI;
import com.ratta.supernote.pluginlib.modules.PluginModule;
import com.ratta.supernote.pluginlib.utils.ConvertUtils;
import java.io.IOException;
import java.io.OutputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.nio.file.StandardCopyOption;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;

/** Talks to the plugin host, the way that `sn-plugin-lib` does from JS. */
final class Plugin {
    private static final String TAG = "line-snap";
    /** The version of `sn-plugin-lib` to pass for; it decides on the units of coordinates. */
    private static final String SDK_VERSION = "0.2.5";
    private static final String[] PERMISSIONS = {
        "plugin.permission.FILE:READ", "plugin.permission.FILE:WRITE"
    };
    private static final int BUTTON = 100;
    /** The files that the button is registered with in turn; see `showButton`. */
    private static final String[] BUTTON_ICONS = {"icon.png", "icon_2.png"};
    private static final int SOLID = 0;
    private static final int SIDE_BUTTON = 1;
    private static final int MIN_PEN_WIDTH = 100;
    private static final int MARKER = 11;
    /** The thickness of the marker that `Snapper.draw` counts on. */
    private static final int MARKER_WIDTH = 100;
    /** How long to wait for another line before saving, in milliseconds. */
    private static final int SAVE_DELAY = 2000;
    /** How old a touch may be to be the tap on the button, which the note app may report late; milliseconds. */
    private static final int TAP_AGE = 1500;
    /** By how much a hand may touch the screen later than the pen that it holds, in milliseconds. */
    private static final int HAND_DELAY = 500;

    private final ReactApplicationContext context;
    private final PluginAppAPI app;
    /** Does what may take a while, one thing at a time. */
    private final HandlerThread thread = new HandlerThread(TAG);
    private Handler handler;

    private final Runnable save = () -> run(this::saveNote);
    /** The settings as `Snapper` takes them. */
    private int divisions;
    private boolean isFree;
    private boolean isTapping;
    private int style = SOLID;
    private int buttonIcon;
    /** Drawn whenever the settings change, for the popover to open at once. */
    private Bitmap panel;
    /** Where the screen was last touched: button events do not say where the button is. */
    private final Touch penTouch = new Touch();
    private final Touch fingerTouch = new Touch();
    /** Where the button was tapped last, if known. */
    private volatile Point button;
    /** Belongs to the main thread, unlike everything else. */
    private final Handler mainThread = new Handler(Looper.getMainLooper());
    private Popover popover;
    private LineTool tool;

    private static final class Touch {
        Point point;
        long time;
    }

    private interface Task {
        void run() throws Throwable;
    }

    private interface Request {
        void send(RequestHostCallback callback);
    }

    /** Takes the place of the module that passes the events of the host on to JS. */
    private final class Events extends PluginModule {
        Events() {
            super(context, app);
        }

        @Override
        public void sendData2RN(String event, Object data) {
            onEvent(event, (ReadableMap) data);
        }
    }

    Plugin(ReactApplicationContext context) {
        this.context = context;
        app = context.getNativeModule(PluginModule.class).getPluginApp();
    }

    void start() {
        thread.start();
        handler = new Handler(thread.getLooper());
        tool = new LineTool(context, new LineTool.Listener() {
            @Override
            public void onStart() {
                post(Plugin.this::readPen);
            }

            @Override
            public void onLine(int id, int[] line, PenInfo pen) {
                post(() -> {
                    boolean isAdded = false;
                    try {
                        addLine(line, pen);
                        isAdded = true;
                    } finally {
                        Snapper.added(id, isAdded);
                    }
                });
            }

            @Override
            public void onTurn() {
                closePopover();
            }
        });
        // Hands itself to the host.
        new Events();
        post(() -> {
            app.reportSdkVersion(SDK_VERSION);
            app.onMounted();
            // Twice, as the toolbar may still have either of the paths from before a restart.
            showButton();
            showButton();
            panel = Popover.drawPanel(divisions, isFree, isTapping, style);
            HostCommonAPI.getInstance().registerPenUpListener(app, 1, "event_pen_up", 1);
            HostCommonAPI.getInstance().registerPenUpListener(app, 2, "motion_event", 1);
            Log.i(TAG, "started without JS");
        });
    }

    void stop() {
        mainThread.post(this::closePopover);
        mainThread.post(tool::stop);
        thread.quitSafely();
    }

    private void post(Task task) {
        handler.post(() -> run(task));
    }

    private static void run(Task task) {
        try {
            task.run();
        } catch (Throwable error) {
            Log.e(TAG, "failed", error);
        }
    }

    /**
     * Shows the settings. A new path makes the note app redraw its toolbar, but there it reads the path that
     * it already had, so all files get the icon. `modifyButton` would not redraw at all.
     */
    private void showButton() throws IOException {
        Path folder = Paths.get(app.getPluginPath());
        int size = Snapper.ICON_SIZE;
        Bitmap icon = Bitmap.createBitmap(
                Snapper.icon(divisions, isFree, isTapping, style), size, size, Bitmap.Config.ARGB_8888);
        for (String file : BUTTON_ICONS) {
            Path copy = folder.resolve(file + ".new");
            try (OutputStream out = Files.newOutputStream(copy)) {
                icon.compress(Bitmap.CompressFormat.PNG, 100, out);
            }
            Files.move(copy, folder.resolve(file), StandardCopyOption.REPLACE_EXISTING);
        }
        buttonIcon = (buttonIcon + 1) % BUTTON_ICONS.length;

        WritableMap button = Arguments.createMap();
        button.putInt("id", BUTTON);
        button.putString("name", "Line Snap");
        button.putString("icon", folder.resolve(BUTTON_ICONS[buttonIcon]).toString());
        button.putInt("showType", 0);

        WritableArray apps = Arguments.createArray();
        apps.pushString("NOTE");

        PluginButtonAPI.getInstance().registerButton(app, SIDE_BUTTON, apps, button, new PromiseImpl(
                result -> {},
                error -> Log.e(TAG, "no button: " + Arrays.toString(error))));
    }

    private void onEvent(String event, ReadableMap data) {
        switch (event) {
            case "plugin_life":
                int state = data.getMap("data").getInt("state");
                // The host waits for this after a button was pressed.
                post(() -> app.onPluginLifeState(state));
                break;
            case "plugin_button_event":
                if (data.getInt("id") == BUTTON) {
                    Point tap = findTap();
                    post(() -> onButton(tap));
                }
                break;
            case "plugin_event":
                if ("motion_event".equals(data.getString("type"))) {
                    onMotion(data.getMap("data"));
                } else if ("event_pen_up".equals(data.getString("type"))) {
                    ReadableArray elements = data.getArray("data");
                    String[] uuids = new String[elements.size()];
                    for (int i = 0; i < uuids.length; i++) {
                        uuids[i] = elements.getMap(i).getString("uuid");
                    }
                    post(() -> onPenUp(uuids));
                }
                break;
            default:
                break;
        }
    }

    private void onMotion(ReadableMap motion) {
        // Other fingers may be on the screen already.
        int action = motion.getInt("action") & MotionEvent.ACTION_MASK;
        if (action == MotionEvent.ACTION_MOVE) {
            return;
        }
        ReadableMap pointer = motion.getArray("pointers").getMap(motion.getInt("actionIndex"));
        boolean isPen = pointer.getInt("toolType") == MotionEvent.TOOL_TYPE_STYLUS;
        synchronized (penTouch) {
            Touch touch = isPen ? penTouch : fingerTouch;
            touch.point = new Point((int) pointer.getDouble("x"), (int) pointer.getDouble("y"));
            touch.time = SystemClock.uptimeMillis();
        }
        if (isPen && action == MotionEvent.ACTION_DOWN) {
            mainThread.post(tool::onPenDown);
        }
    }

    /** Where the button was just tapped, or `null`. Buttons react when the pen or finger is lifted. */
    private Point findTap() {
        synchronized (penTouch) {
            boolean isPen = penTouch.point != null && penTouch.time > fingerTouch.time - HAND_DELAY;
            Touch touch = isPen ? penTouch : fingerTouch;
            return SystemClock.uptimeMillis() - touch.time < TAP_AGE ? touch.point : null;
        }
    }

    /** Opens the popover, or closes it if it is open. */
    private void onButton(Point tap) {
        if (tap != null) {
            button = tap;
        }
        int divisions = this.divisions;
        boolean isFree = this.isFree;
        boolean isTapping = this.isTapping;
        int style = this.style;
        Bitmap panel = this.panel;
        Point place = button;
        Log.i(TAG, "button tapped at " + tap);
        mainThread.post(() -> run(() -> {
            if (popover != null && popover.wasOpen()) {
                closePopover();
                return;
            }
            long begin = System.nanoTime();
            popover = new Popover(context, place, panel, divisions, isFree, isTapping, style,
                    new Popover.Listener() {
                        @Override
                        public void onChoice(int[] settings) {
                            post(() -> choose(settings[0], settings[1] != 0, settings[2] != 0, settings[3]));
                        }

                        @Override
                        public void onClose() {
                            tool.setBusy(false);
                        }
                    });
            long drawn = System.nanoTime();
            tool.setBusy(true);
            popover.open();
            Log.i(TAG, "popover: " + millis(drawn - begin) + " to draw, "
                    + millis(System.nanoTime() - drawn) + " to open");
        }));
    }

    private void closePopover() {
        if (popover != null) {
            popover.close();
            popover = null;
        }
    }

    private void choose(int divisions, boolean isFree, boolean isTapping, int style) throws Exception {
        boolean isAllowed = true;
        for (String permission : PERMISSIONS) {
            isAllowed = isAllowed && (divisions == 0 || isAllowed(permission));
        }
        this.divisions = isAllowed ? divisions : 0;
        this.isFree = isFree;
        this.isTapping = isTapping;
        this.style = style;
        showButton();
        panel = Popover.drawPanel(this.divisions, isFree, isTapping, style);
        int allowed = this.divisions;
        Point button = this.button;
        if (allowed != 0) {
            // Otherwise the first line would not have the width of the pen.
            readPen();
        }
        mainThread.post(() -> tool.set(allowed, isFree, isTapping, style, button));
        Log.i(TAG, "divisions " + this.divisions + ", free " + isFree + ", taps " + isTapping + ", style " + style);
        if (!isAllowed) {
            showDialog("Line Snap needs to read and change the note");
        }
    }

    private void showDialog(String text) {
        Log.i(TAG, text);
        HostUIAPI.getInstance().showRattaDialog(context.getCurrentActivity(), text, "Close", "OK",
                false, new RattaDialogListener() {
                    @Override
                    public void onConfirm() {}

                    @Override
                    public void onCancel() {}
                });
    }

    /** The note app drew something after all. */
    private void onPenUp(String[] uuids) {
        for (String uuid : uuids) {
            // The host keeps it until then.
            app.removeTrail(uuid);
        }
        if (divisions != 0) {
            Log.i(TAG, "the pen was not blocked");
            mainThread.post(tool::updateWritable);
        }
    }

    private void readPen() throws Exception {
        PenInfo pen = (PenInfo) request("getPenInfo", callback ->
                HostCommonAPI.getInstance().getPenInfo(app, callback));
        mainThread.post(() -> tool.setPen(pen));
    }

    private void addLine(int[] line, PenInfo pen) throws Exception {
        long begin = System.nanoTime();
        int width = Math.max(pen.width, MIN_PEN_WIDTH);
        WritableMap geometry =
                ConvertUtils.geometry2Map(style == SOLID ? solid(line, pen, width) : styled(line, pen, width));
        // Unlike the calls for elements, this one keeps the undo history.
        request("insertGeometry", callback ->
                HostCommonAPI.getInstance().insertGeometry(app, geometry, callback));
        Log.i(TAG, "added " + Arrays.toString(line) + ": divisions " + divisions + ", style " + style
                + ", pen " + pen.type + ", color " + pen.color + ", width " + pen.width + "; "
                + millis(System.nanoTime() - begin));
        mainThread.post(tool::updateWritable);
        handler.removeCallbacks(save);
        handler.postDelayed(save, SAVE_DELAY);
    }

    private static Geometry solid(int[] line, PenInfo pen, int width) {
        Geometry geometry = new Geometry();
        geometry.setType("straightLine");
        geometry.setPenColor(pen.color);
        // Strokes and geometries number the pressure pen differently.
        geometry.setPenType(pen.type == 1 ? 16 : pen.type);
        geometry.setPenWidth(width);
        geometry.setPoints(Arrays.asList(new Point(line[0], line[1]), new Point(line[2], line[3])));
        return geometry;
    }

    /** One path, so that the eraser removes all of the line at once. */
    private Geometry styled(int[] line, PenInfo pen, int width) {
        int[] path = Snapper.draw(line, style, width);
        List<Point> points = new ArrayList<>();
        for (int i = 0; i < path.length; i += 2) {
            points.add(new Point(path[i], path[i + 1]));
        }

        Geometry geometry = new Geometry();
        geometry.setType("straightLine");
        geometry.setPenColor(pen.color);
        geometry.setPenType(MARKER);
        geometry.setPenWidth(MARKER_WIDTH);
        geometry.setPoints(points);
        return geometry;
    }

    /**
     * The note app keeps what plugins add in memory only. When the host dies it opens the note again, which
     * loses the lines unless the note was saved.
     */
    private void saveNote() throws Exception {
        long begin = System.nanoTime();
        request("saveCurrentNote", callback ->
                HostCommonAPI.getInstance().saveCurrentNote(app, callback));
        Log.i(TAG, "saved in " + millis(System.nanoTime() - begin));
    }

    private boolean isAllowed(String permission) throws Exception {
        if (HostCommonAPI.getInstance().hasPermission(app, permission) == 1) {
            return true;
        }
        CompletableFuture<Integer> answer = new CompletableFuture<>();
        HostCommonAPI.getInstance().requestPermission(app, permission, null,
                new PermissionRequestCallback() {
                    @Override
                    public void onResult(int result) {
                        answer.complete(result);
                    }

                    @Override
                    public void onError(PluginException error) {
                        answer.completeExceptionally(error);
                    }
                });
        // Up to the user, so this may take a while.
        return answer.get(2, TimeUnit.MINUTES) >= 1;
    }

    /** Sends a request to the host and waits for the result. */
    private static Object request(String name, Request request) throws Exception {
        CompletableFuture<PluginAPIResponse> future = new CompletableFuture<>();
        request.send(future::complete);
        PluginAPIResponse response = future.get(10, TimeUnit.SECONDS);
        if (!response.isSuccess()) {
            throw new IllegalStateException(name + ": " + response);
        }
        return response.getResult();
    }

    private static String millis(long nanos) {
        return nanos / 10_000 / 100.0 + " ms";
    }
}
