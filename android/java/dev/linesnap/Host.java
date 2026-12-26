package dev.linesnap;

import android.graphics.Point;
import android.graphics.Rect;
import com.facebook.react.bridge.Arguments;
import com.facebook.react.bridge.ReactApplicationContext;
import com.facebook.react.bridge.ReadableMap;
import com.facebook.react.bridge.WritableMap;
import com.ratta.supernote.plugincommon.data.common.PenInfo;
import com.ratta.supernote.plugincommon.data.common.trail.Geometry;
import com.ratta.supernote.plugincommon.data.note.NoteStyle;
import com.ratta.supernote.plugincommon.error.PluginException;
import com.ratta.supernote.plugincommon.response.PluginAPIResponse;
import com.ratta.supernote.pluginlib.api.HostCommonAPI;
import com.ratta.supernote.pluginlib.api.HostUIAPI;
import com.ratta.supernote.pluginlib.callback.PermissionRequestCallback;
import com.ratta.supernote.pluginlib.callback.RattaDialogListener;
import com.ratta.supernote.pluginlib.callback.RequestHostCallback;
import com.ratta.supernote.pluginlib.core.PluginAppAPI;
import com.ratta.supernote.pluginlib.modules.PluginModule;
import com.ratta.supernote.pluginlib.utils.ConvertUtils;
import java.util.Arrays;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;
import java.util.stream.IntStream;

/**
 * The API of the plugin host, used the way that `sn-plugin-lib` does from JS. Many calls wait for
 * an answer, so they are not for the main thread.
 */
final class Host {
    /** The version of `sn-plugin-lib` to pass for; it decides on the units of coordinates. */
    private static final String SDK_VERSION = "0.2.5";
    private static final String[] PERMISSIONS = {
        "plugin.permission.FILE:READ", "plugin.permission.FILE:WRITE"
    };

    interface Listener {
        /** May come from any thread. */
        void onEvent(String event, ReadableMap data);
    }

    /** What is selected with the lasso. */
    static final class Lasso {
        /** Where all of it was when it was selected, whatever the user did to it since. */
        final Rect bounds;
        /** The ends of its lines as they are now: x, y, x, y for each. */
        final int[] lines;

        Lasso(Rect bounds, int[] lines) {
            this.bounds = bounds;
            this.lines = lines;
        }

        @Override
        public String toString() {
            return bounds + " with " + Arrays.toString(lines);
        }
    }

    private interface Request {
        void send(RequestHostCallback callback);
    }

    /** Takes the place of the module that passes the events of the host on to JS. */
    private final class Events extends PluginModule {
        private final Listener listener;

        Events(Listener listener) {
            super(context, app);
            this.listener = listener;
        }

        @Override
        public void sendData2RN(String event, Object data) {
            listener.onEvent(event, (ReadableMap) data);
        }
    }

    final PluginAppAPI app;
    private final ReactApplicationContext context;

    Host(ReactApplicationContext context) {
        this.context = context;
        app = context.getNativeModule(PluginModule.class).getPluginApp();
    }

    /** From now on the listener gets all events. */
    void listen(Listener listener) {
        // Hands itself to the host.
        new Events(listener);
    }

    /** Tells the host that the plugin runs. */
    void mount() {
        app.reportSdkVersion(SDK_VERSION);
        app.onMounted();
    }

    /** Asks for the events of touches and of strokes that the note app draws. */
    void registerPen() throws Throwable {
        HostCommonAPI.getInstance().registerPenUpListener(app, 1, "event_pen_up", 1);
        HostCommonAPI.getInstance().registerPenUpListener(app, 2, "motion_event", 1);
    }

    PenInfo readPen() throws Exception {
        return (PenInfo) request("getPenInfo", callback ->
                HostCommonAPI.getInstance().getPenInfo(app, callback));
    }

    /** The name of the template that the open page has. */
    String readTemplate() throws Exception {
        HostCommonAPI host = HostCommonAPI.getInstance();
        String path = (String) request("getCurrentFilePath", callback ->
                host.getCurrentFilePath(app, callback));
        int page = ((Number) request("getCurrentPageNum", callback ->
                host.getCurrentPageNum(app, callback))).intValue();
        NoteStyle style = (NoteStyle) request("getNotePageTemplate", callback ->
                host.getNotePageTemplate(app, path, page, callback));
        return style.name == null ? "" : style.name;
    }

    /** Unlike the calls for elements, this one keeps the undo history. */
    void insert(Geometry geometry) throws Exception {
        WritableMap map = ConvertUtils.geometry2Map(geometry);
        request("insertGeometry", callback ->
                HostCommonAPI.getInstance().insertGeometry(app, map, callback));
    }

    /**
     * Fills what is drawn around a point, as one step to undo. False if that is not possible.
     * Unlike the other calls, this one takes what `Snapper.toCanvas` returns.
     */
    boolean fill(int x, int y, int color) throws Exception {
        WritableMap point = Arguments.createMap();
        point.putInt("x", x);
        point.putInt("y", y);
        return (Boolean) request("fillRegionByPoint", callback ->
                HostCommonAPI.getInstance().fillRegionByPoint(app, point, color, callback));
    }

    /** What is selected now, or `null`. */
    Lasso readLasso() throws Exception {
        HostCommonAPI host = HostCommonAPI.getInstance();
        PluginAPIResponse bounds = ask(callback -> host.getLassoRect(app, callback));
        PluginAPIResponse geometries = ask(callback -> host.getLassoGeometries(app, callback));
        // Without a selection that is an error.
        if (!bounds.isSuccess() || !geometries.isSuccess()) {
            return null;
        }
        int[] lines = ((List<?>) geometries.getResult()).stream()
                .map(geometry -> ((Geometry) geometry).getPoints())
                .filter(points -> points != null && points.size() > 1)
                .flatMapToInt(points -> {
                    Point start = points.get(0);
                    Point end = points.get(points.size() - 1);
                    return IntStream.of(start.x, start.y, end.x, end.y);
                })
                .toArray();
        return new Lasso((Rect) bounds.getResult(), lines);
    }

    /**
     * Moves what is selected. The note app only changes the page once the user is done with the
     * selection, as one step to undo along with what the user did.
     */
    void moveLasso(Rect bounds) throws Exception {
        WritableMap map = Arguments.createMap();
        map.putInt("left", bounds.left);
        map.putInt("top", bounds.top);
        map.putInt("right", bounds.right);
        map.putInt("bottom", bounds.bottom);
        request("resizeLassoRect", callback ->
                HostCommonAPI.getInstance().resizeLassoRect(app, map, null, callback));
    }

    void saveNote() throws Exception {
        request("saveCurrentNote", callback ->
                HostCommonAPI.getInstance().saveCurrentNote(app, callback));
    }

    /** Whether the plugin may change notes. Asks the user if that is not decided yet. */
    boolean isAllowed() throws Exception {
        for (String permission : PERMISSIONS) {
            if (!isAllowed(permission)) {
                return false;
            }
        }
        return true;
    }

    void showDialog(String text) {
        HostUIAPI.getInstance().showRattaDialog(context.getCurrentActivity(), text, "Close", "OK",
                false, new RattaDialogListener() {
                    @Override
                    public void onConfirm() {}

                    @Override
                    public void onCancel() {}
                });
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
        PluginAPIResponse response = ask(request);
        if (!response.isSuccess()) {
            throw new IllegalStateException(name + ": " + response);
        }
        return response.getResult();
    }

    /** The same, but errors are answers too. */
    private static PluginAPIResponse ask(Request request) throws Exception {
        CompletableFuture<PluginAPIResponse> future = new CompletableFuture<>();
        request.send(future::complete);
        return future.get(10, TimeUnit.SECONDS);
    }
}
