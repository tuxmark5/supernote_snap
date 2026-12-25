package dev.linesnap;

import android.graphics.Point;
import android.os.Handler;
import android.os.HandlerThread;
import android.util.Log;
import android.util.SizeF;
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
    private static final int SIDE_BUTTON = 1;
    private static final int STROKE = 0;
    private static final int GEOMETRY = 700;
    private static final int MIN_PEN_WIDTH = 100;
    /** How long to wait for another stroke before saving, in milliseconds. */
    private static final int SAVE_DELAY = 2000;

    private final ReactApplicationContext context;
    private final PluginAppAPI app;
    /** Does all the work, one thing at a time, as an update may renumber the elements of the page. */
    private final HandlerThread thread = new HandlerThread(TAG);
    private Handler handler;

    private final Runnable save = () -> run(this::saveNote);
    private Mode mode = Mode.OFF;

    /** What the button goes through. */
    private enum Mode {
        OFF("icon_off.png", "icon.png", 0),
        GRID("icon_grid.png", "icon_2.png", 1),
        HALF_GRID("icon_half.png", "icon_3.png", 2);

        final String icon;
        /** The file that the button is registered with in this mode; see `showButton`. */
        final String buttonIcon;
        /** Into how many parts to divide the cells of the grid. */
        final int divisions;

        Mode(String icon, String buttonIcon, int divisions) {
            this.icon = icon;
            this.buttonIcon = buttonIcon;
            this.divisions = divisions;
        }

        Mode next() {
            return values()[(ordinal() + 1) % values().length];
        }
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
        // Hands itself to the host.
        new Events();
        post(() -> {
            app.reportSdkVersion(SDK_VERSION);
            app.onMounted();
            showButton();
            HostCommonAPI.getInstance().registerPenUpListener(app, 1, "event_pen_up", 1);
            Log.i(TAG, "started without JS");
        });
    }

    void stop() {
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
     * Shows the mode. A new path makes the note app redraw its toolbar, but there it reads
     * the path that it already had, so all files get the icon. `modifyButton` would not redraw at all.
     */
    private void showButton() throws IOException {
        Path folder = Paths.get(app.getPluginPath());
        Path icon = folder.resolve(mode.icon);
        for (Mode each : Mode.values()) {
            Path copy = folder.resolve(each.buttonIcon + ".new");
            Files.copy(icon, copy, StandardCopyOption.REPLACE_EXISTING);
            Files.move(copy, folder.resolve(each.buttonIcon), StandardCopyOption.REPLACE_EXISTING);
        }

        WritableMap button = Arguments.createMap();
        button.putInt("id", BUTTON);
        button.putString("name", "Line Snap");
        button.putString("icon", folder.resolve(mode.buttonIcon).toString());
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
                if ("event_pen_up".equals(data.getString("type"))) {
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

    private void onButton() throws IOException {
        String problem;
        try {
            problem = switchMode();
        } catch (Throwable error) {
            Log.e(TAG, "failed", error);
            problem = "Line Snap failed: " + error.getMessage();
        }
        showButton();
        Log.i(TAG, "mode " + mode);
        if (problem != null) {
            showDialog(problem);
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

    /** Returns what the user should know, if anything. */
    private String switchMode() throws Exception {
        Mode next = mode.next();
        for (String permission : PERMISSIONS) {
            if (next != Mode.OFF && !isAllowed(permission)) {
                mode = Mode.OFF;
                return "Line Snap needs to read and change the note";
            }
        }
        mode = next;
        return null;
    }

    private void onPenUp(String[] uuids) {
        for (String uuid : uuids) {
            try {
                Element element = app.getTrail(uuid);
                if (mode != Mode.OFF && element != null) {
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
                (int) size.getHeight(), mode.divisions);
        long snapped = System.nanoTime();

        int number = element.getTrailNumInPage();
        int layer = element.getLayerNum();
        String about = "#" + number + ", " + mode + ", page " + page + " of " + size + ", layer " + layer + ", pen "
                + stroke.getPenType() + ", width " + element.getThickness() + ", "
                + stroke.getPoints().length / 2 + " points; " + millis(located - begin)
                + " to locate, " + millis(snapped - located) + " to snap";

        if (line == null) {
            Log.i(TAG, "left alone: " + about);
            return;
        }

        Geometry geometry = new Geometry();
        geometry.setType("straightLine");
        geometry.setPenColor(stroke.getPenColor());
        // Strokes and geometries number the pressure pen differently.
        geometry.setPenType(stroke.getPenType() == 1 ? 16 : stroke.getPenType());
        geometry.setPenWidth(Math.max(element.getThickness(), MIN_PEN_WIDTH));
        geometry.setPoints(Arrays.asList(new Point(line[0], line[1]), new Point(line[2], line[3])));

        Element created = new Element();
        created.setUUID(UUID.randomUUID().toString());
        created.setType(GEOMETRY);
        created.setTrailNumInPage(1);
        created.setPageNum(element.getPageNum());
        created.setLayerNum(layer);
        created.setGeometry(geometry);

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
