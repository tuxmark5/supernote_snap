package dev.linesnap;

import android.graphics.Bitmap;
import android.graphics.Point;
import android.os.Handler;
import android.os.HandlerThread;
import android.os.Looper;
import android.util.Log;
import android.util.SizeF;
import android.view.MotionEvent;
import com.facebook.react.bridge.Arguments;
import com.facebook.react.bridge.PromiseImpl;
import com.facebook.react.bridge.ReactApplicationContext;
import com.facebook.react.bridge.ReadableArray;
import com.facebook.react.bridge.ReadableMap;
import com.facebook.react.bridge.WritableArray;
import com.facebook.react.bridge.WritableMap;
import com.ratta.supernote.plugincommon.data.common.trail.Element;
import com.ratta.supernote.plugincommon.data.common.trail.Geometry;
import com.ratta.supernote.plugincommon.data.common.trail.Stroke;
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
import java.io.IOException;
import java.io.OutputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.nio.file.StandardCopyOption;
import java.util.Arrays;
import java.util.Collections;
import java.util.UUID;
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
    private static final int STROKE = 0;
    private static final int GEOMETRY = 700;
    private static final int MIN_PEN_WIDTH = 100;
    private static final int MARKER = 11;
    /** The thickness of the marker that `Snapper.draw` counts on. */
    private static final int MARKER_WIDTH = 100;
    /** Coordinates in pixels of the page. */
    private static final int PIXELS = 1;
    /** How long to wait for another stroke before saving, in milliseconds. */
    private static final int SAVE_DELAY = 2000;

    private final ReactApplicationContext context;
    private final PluginAppAPI app;
    /** Does all the work, one thing at a time, as an update may renumber the elements of the page. */
    private final HandlerThread thread = new HandlerThread(TAG);
    private Handler handler;

    private final Runnable save = () -> run(this::saveNote);
    /** The settings as `Snapper` takes them. */
    private int divisions;
    private int style = SOLID;
    private int buttonIcon;
    /** Drawn whenever the settings change, for the popover to open at once. */
    private Bitmap panel;
    /** Where the screen was last touched: button events do not say where the button is. */
    private volatile Point touch;
    /** Belongs to the main thread, unlike everything else. */
    private final Handler mainThread = new Handler(Looper.getMainLooper());
    private Popover popover;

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
        // Hands itself to the host.
        new Events();
        post(() -> {
            app.reportSdkVersion(SDK_VERSION);
            app.onMounted();
            // Twice, as the toolbar may still have either of the paths from before a restart.
            showButton();
            showButton();
            panel = Popover.drawPanel(divisions, style);
            HostCommonAPI.getInstance().registerPenUpListener(app, 1, "event_pen_up", 1);
            HostCommonAPI.getInstance().registerPenUpListener(app, 2, "motion_event", 1);
            Log.i(TAG, "started without JS");
        });
    }

    void stop() {
        mainThread.post(this::closePopover);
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
                Snapper.icon(divisions, style), size, size, Bitmap.Config.ARGB_8888);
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
                    post(this::onButton);
                }
                break;
            case "plugin_event":
                if ("motion_event".equals(data.getString("type"))) {
                    ReadableMap motion = data.getMap("data");
                    if (motion.getInt("action") == MotionEvent.ACTION_DOWN) {
                        touch = new Point((int) motion.getDouble("x"), (int) motion.getDouble("y"));
                    }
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

    /** Opens the popover, or closes it if it is open. */
    private void onButton() {
        int divisions = this.divisions;
        int style = this.style;
        Bitmap panel = this.panel;
        Point tap = touch;
        Log.i(TAG, "button tapped at " + tap);
        mainThread.post(() -> run(() -> {
            if (popover != null && popover.wasOpen()) {
                closePopover();
                return;
            }
            long begin = System.nanoTime();
            popover = new Popover(context, tap, panel, divisions, style,
                    settings -> post(() -> choose(settings[0], settings[1])));
            long drawn = System.nanoTime();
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

    private void choose(int divisions, int style) throws Exception {
        boolean isAllowed = true;
        for (String permission : PERMISSIONS) {
            isAllowed = isAllowed && (divisions == 0 || isAllowed(permission));
        }
        this.divisions = isAllowed ? divisions : 0;
        this.style = style;
        showButton();
        panel = Popover.drawPanel(this.divisions, style);
        Log.i(TAG, "divisions " + this.divisions + ", style " + style);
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

    private void onPenUp(String[] uuids) {
        for (String uuid : uuids) {
            try {
                Element element = app.getTrail(uuid);
                if (divisions != 0 && element != null) {
                    snap(element);
                }
            } catch (Throwable error) {
                Log.e(TAG, "failed", error);
            } finally {
                app.removeTrail(uuid);
            }
        }
    }

    private void snap(Element element) throws Exception {
        Stroke stroke = element.getStroke();
        if (element.getType() != STROKE || stroke == null || stroke.getPoints() == null) {
            return;
        }

        long begin = System.nanoTime();
        int page = currentPage();
        SizeF size = pageSize(currentPath(), page);
        long located = System.nanoTime();
        int[] line = Snapper.snap(stroke.getPoints(), (int) size.getWidth(),
                (int) size.getHeight(), divisions);
        long snapped = System.nanoTime();

        int number = element.getTrailNumInPage();
        int layer = element.getLayerNum();
        String about = "#" + number + ", divisions " + divisions + ", style " + style + ", page " + page + " of " + size + ", layer " + layer + ", pen "
                + stroke.getPenType() + ", width " + element.getThickness() + ", "
                + stroke.getPoints().length / 2 + " points; " + millis(located - begin)
                + " to locate, " + millis(snapped - located) + " to snap";

        if (line == null) {
            Log.i(TAG, "left alone: " + about);
            return;
        }

        Element created = new Element();
        created.setUUID(UUID.randomUUID().toString());
        created.setTrailNumInPage(1);
        created.setPageNum(element.getPageNum());
        created.setLayerNum(layer);
        int width = Math.max(element.getThickness(), MIN_PEN_WIDTH);
        if (style == SOLID) {
            created.setType(GEOMETRY);
            created.setGeometry(solid(line, stroke, width));
        } else {
            created.setType(STROKE);
            created.setPointCoordType(PIXELS);
            created.setThickness(MARKER_WIDTH);
            created.setStroke(styled(line, stroke, width));
        }

        // The host looks elements up by their UUID.
        app.addTrail(created);
        try {
            WritableArray insert = Arguments.createArray();
            insert.pushMap(app.trail2Map(created));
            request("batchUpdatePageElements", callback ->
                    HostCommonAPI.getInstance().batchUpdatePageElements(
                            app, Collections.singletonList(number), insert, page, layer, callback));
        } finally {
            app.removeTrail(created.getUUID());
        }
        handler.removeCallbacks(save);
        handler.postDelayed(save, SAVE_DELAY);

        Log.i(TAG, "snapped to " + Arrays.toString(line) + ": " + about + ", "
                + millis(System.nanoTime() - snapped) + " to replace");
    }

    private static Geometry solid(int[] line, Stroke drawn, int width) {
        Geometry geometry = new Geometry();
        geometry.setType("straightLine");
        geometry.setPenColor(drawn.getPenColor());
        // Strokes and geometries number the pressure pen differently.
        geometry.setPenType(drawn.getPenType() == 1 ? 16 : drawn.getPenType());
        geometry.setPenWidth(width);
        geometry.setPoints(Arrays.asList(new Point(line[0], line[1]), new Point(line[2], line[3])));
        return geometry;
    }

    /** One stroke, so that the eraser removes all of the line at once. */
    private Stroke styled(int[] line, Stroke drawn, int width) {
        int[] points = Snapper.draw(line, style, width);
        short[] pressures = new short[points.length / 2];
        Arrays.fill(pressures, (short) 2000);
        boolean[] flags = new boolean[pressures.length];
        Arrays.fill(flags, true);

        Stroke stroke = new Stroke();
        stroke.setPenColor(drawn.getPenColor());
        stroke.setPenType(MARKER);
        stroke.setPoints(points);
        stroke.setPressures(pressures);
        stroke.setFlagDraw(flags);
        return stroke;
    }

    private SizeF pageSize(String path, int page) throws Exception {
        Request get = callback ->
                HostCommonAPI.getInstance().getPageSize(app, path, page, callback);
        try {
            return (SizeF) request("getPageSize", get);
        } catch (IllegalStateException error) {
            // The file does not have a new page until it is saved.
            saveNote();
            return (SizeF) request("getPageSize", get);
        }
    }

    /**
     * The note app keeps what plugins change in memory only. When the host dies it opens the note again,
     * which brings back the strokes as they were drawn, unless the note was saved.
     */
    private void saveNote() throws Exception {
        long begin = System.nanoTime();
        request("saveCurrentNote", callback ->
                HostCommonAPI.getInstance().saveCurrentNote(app, callback));
        Log.i(TAG, "saved in " + millis(System.nanoTime() - begin));
    }

    private String currentPath() throws Exception {
        return (String) request("getCurrentFilePath", callback ->
                HostCommonAPI.getInstance().getCurrentFilePath(app, callback));
    }

    private int currentPage() throws Exception {
        return ((Number) request("getCurrentPageNum", callback ->
                HostCommonAPI.getInstance().getCurrentPageNum(app, callback))).intValue();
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
