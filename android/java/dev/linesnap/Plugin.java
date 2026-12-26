package dev.linesnap;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.Point;
import android.os.Handler;
import android.os.HandlerThread;
import android.os.Looper;
import android.util.Log;
import android.view.Display;
import android.view.WindowManager;
import com.facebook.react.bridge.ReactApplicationContext;
import com.facebook.react.bridge.ReadableArray;
import com.facebook.react.bridge.ReadableMap;
import com.ratta.supernote.plugincommon.data.common.PenInfo;
import java.util.Arrays;

/** Has the settings, and connects the host, the button, the popover and the tool. */
final class Plugin {
    static final String TAG = "line-snap";
    /** How long to wait for another line before saving, in milliseconds. */
    private static final int SAVE_DELAY = 2000;
    /**
     * When to look at the selection after the pen was lifted, in milliseconds. Dragged ones should
     * snap at once, but new ones take the note app a while.
     */
    private static final int[] SELECTION_TIMES = {80, 250, 700};

    private final ReactApplicationContext context;
    private final Display display;
    private final Host host;
    private final ToolbarButton button;
    private final Touches touches = new Touches();
    private final Selection selection;
    private final NoteLog noteLog = new NoteLog(new NoteLog.Listener() {
        @Override
        public void onTool(NoteLog.Tool tool) {
            setTool(tool);
        }

        @Override
        public void onView(int mode, int x, int y) {
            noteView = new int[] {mode, x, y};
            mainThread.post(() -> tool.updateView());
        }
    });

    // What may take a while, one thing at a time. Button events look at some of it too.
    private final HandlerThread thread = new HandlerThread(TAG);
    private Handler worker;
    private final Runnable save = () -> run(this::saveNote);
    private final Runnable readTemplate = () -> run(this::readTemplate);
    private final Runnable moveSelection = () -> run(this::moveSelection);
    /** The name of the template of the page, as last seen. */
    private String template = "";
    /** What the user chose, for `Snapper`; off at first. */
    private volatile int settings;
    /** Drawn whenever the settings change, for the popover to open at once. */
    private volatile Bitmap panel;
    /** What is selected in the note app. */
    private volatile NoteLog.Tool noteTool = NoteLog.Tool.PEN;
    /** What the note app says about its view: the mode, x and y for `Snapper.view`. */
    private volatile int[] noteView = {0, 0, 0};
    /** Where the button was tapped last, if known. */
    private volatile Point tapped;

    // What belongs to the main thread.
    private final Handler mainThread = new Handler(Looper.getMainLooper());
    private volatile Popover popover;
    private LineTool tool;

    private interface Task {
        void run() throws Throwable;
    }

    Plugin(ReactApplicationContext context) {
        this.context = context;
        display = ((WindowManager) context.getSystemService(Context.WINDOW_SERVICE))
                .getDefaultDisplay();
        host = new Host(context);
        button = new ToolbarButton(host.app);
        selection = new Selection(host);
    }

    void start() {
        thread.start();
        worker = new Handler(thread.getLooper());
        tool = new LineTool(context, this::view, new LineTool.Listener() {
            @Override
            public void onStart() {
                post(Plugin.this::readPen);
            }

            @Override
            public void onNear() {
                worker.removeCallbacks(readTemplate);
                worker.post(readTemplate);
            }

            @Override
            public void onLine(Line line, int template, PenInfo pen) {
                post(() -> addLine(line, template, pen));
            }

            @Override
            public void onFill(int x, int y, int template) {
                post(() -> fill(x, y, template));
            }

            @Override
            public void onTurn() {
                closePopover();
            }
        });
        noteLog.start();
        host.listen(this::onEvent);
        post(() -> {
            host.mount();
            // Twice, as the toolbar may still have either of the paths from before a restart.
            button.show(settings);
            button.show(settings);
            panel = Popover.drawPanel(settings);
            host.registerPen();
            Log.i(TAG, "started without JS");
        });
    }

    void stop() {
        noteLog.stop();
        mainThread.post(this::closePopover);
        mainThread.post(tool::stop);
        thread.quitSafely();
    }

    private void post(Task task) {
        worker.post(() -> run(task));
    }

    private static void run(Task task) {
        try {
            task.run();
        } catch (Throwable error) {
            Log.e(TAG, "failed", error);
        }
    }

    private void onEvent(String event, ReadableMap data) {
        switch (event) {
            case "plugin_life":
                int state = data.getMap("data").getInt("state");
                // The host waits for this after a button was pressed.
                post(() -> host.app.onPluginLifeState(state));
                break;
            case "plugin_button_event":
                if (data.getInt("id") == ToolbarButton.ID) {
                    onButton(touches.findTap());
                }
                break;
            case "plugin_event":
                onPenEvent(data);
                break;
            default:
                break;
        }
    }

    private void onPenEvent(ReadableMap event) {
        String type = event.getString("type");
        if ("motion_event".equals(type)) {
            switch (touches.add(event.getMap("data"))) {
                case PEN_DOWN:
                    worker.removeCallbacks(moveSelection);
                    mainThread.post(tool::onPenDown);
                    break;
                case PEN_UP:
                    onPenUp();
                    break;
                default:
                    break;
            }
        } else if ("event_pen_up".equals(type)) {
            ReadableArray elements = event.getArray("data");
            String[] uuids = new String[elements.size()];
            for (int i = 0; i < uuids.length; i++) {
                uuids[i] = elements.getMap(i).getString("uuid");
            }
            post(() -> onNoteDrawn(uuids));
        }
    }

    private void setTool(NoteLog.Tool noteTool) {
        Log.i(TAG, "tool: " + noteTool);
        this.noteTool = noteTool;
        mainThread.post(() -> tool.setPenSelected(noteTool == NoteLog.Tool.PEN));
    }

    /** Which part of the page is on the screen, for `Snapper`. */
    private int view() {
        int[] view = noteView;
        return Snapper.view(display.getRotation(), view[0], view[1], view[2]);
    }

    private void onPenUp() {
        if (Snapper.hasLines(settings) && noteTool == NoteLog.Tool.LASSO) {
            for (int time : SELECTION_TIMES) {
                worker.postDelayed(moveSelection, time);
            }
        }
    }

    private void moveSelection() throws Exception {
        selection.update(settings, view(), touches.lastStroke());
    }

    /** The note app drew something after all. */
    private void onNoteDrawn(String[] uuids) {
        for (String uuid : uuids) {
            // The host keeps it until then.
            host.app.removeTrail(uuid);
        }
        if (Snapper.isOn(settings) && noteTool == NoteLog.Tool.PEN) {
            Log.i(TAG, "the pen was not blocked");
            mainThread.post(tool::updateWritable);
        }
    }

    /** Opens the popover, or closes it if it is open. Runs on a thread of the host. */
    private void onButton(Point tap) {
        Popover before = popover;
        if (before != null && before.wasOpen()) {
            mainThread.post(this::closePopover);
            return;
        }
        if (tap != null) {
            tapped = tap;
        }
        Point button = tapped;
        int settings = this.settings;
        Bitmap panel = this.panel;
        int rotation = display.getRotation();
        int[] place = Snapper.place(
                button == null ? -1 : button.x, button == null ? -1 : button.y, rotation);
        // At once, as the window takes much longer.
        Snapper.showInk(settings, place, rotation);
        mainThread.post(() -> run(() -> openPopover(place, panel, settings)));
        Log.i(TAG, "button tapped at " + tap);
    }

    private void openPopover(int[] place, Bitmap panel, int settings) {
        long begin = System.nanoTime();
        closePopover();
        popover = new Popover(context, place, panel, settings, new Popover.Listener() {
            @Override
            public void onChoice(int chosen) {
                post(() -> choose(chosen));
            }

            @Override
            public void onClose() {
                tool.setBusy(false);
            }
        });
        tool.setBusy(true);
        popover.open();
        Log.i(TAG, "popover opened in " + millis(begin));
    }

    private void closePopover() {
        if (popover != null) {
            popover.close();
            popover = null;
        }
    }

    private void choose(int chosen) throws Exception {
        boolean isAllowed = !Snapper.isOn(chosen) || host.isAllowed();
        selection.forget();
        settings = isAllowed ? chosen : Snapper.turnOff(chosen);
        button.show(settings);
        panel = Popover.drawPanel(settings);
        if (Snapper.isOn(settings)) {
            // Otherwise the first line would not have the width of the pen.
            readPen();
            readTemplate();
        }
        int allowed = settings;
        Point place = tapped;
        mainThread.post(() -> tool.set(allowed, place));
        Log.i(TAG, Snapper.describe(settings));
        if (!isAllowed) {
            host.showDialog("SnapSnap needs to read and change the note");
        }
    }

    private void readPen() throws Exception {
        PenInfo pen = host.readPen();
        mainThread.post(() -> tool.setPen(pen));
    }

    private void readTemplate() throws Exception {
        long begin = System.nanoTime();
        String name = host.readTemplate();
        if (!name.equals(template)) {
            template = name;
            Log.i(TAG, "template " + name + ", read in " + millis(begin));
        }
        int known = Snapper.template(name);
        mainThread.post(() -> tool.setTemplate(known));
    }

    private void addLine(Line line, int template, PenInfo pen) throws Exception {
        long begin = System.nanoTime();
        boolean isAdded = false;
        try {
            host.insert(line.toGeometry(settings, template, pen));
            isAdded = true;
        } finally {
            Snapper.added(line.id, isAdded);
        }
        Log.i(TAG, "added " + Arrays.toString(line.ends) + " in " + millis(begin) + ": "
                + Snapper.describe(settings) + ", pen " + pen.type + ", color " + pen.color
                + ", width " + pen.width);
        onChanged();
    }

    private void fill(int x, int y, int template) throws Exception {
        int color = Snapper.shade(settings);
        if (color == Snapper.NOTHING) {
            return;
        }
        long begin = System.nanoTime();
        int view = view();
        boolean isClosed = Snapper.isClosed(x, y, template, view);
        String checked = millis(begin);
        int[] at = Snapper.toCanvas(x, y, view);
        boolean isFilled = isClosed && host.fill(at[0], at[1], color);
        Log.i(TAG, "fill at " + x + ", " + y + " with " + color + ": closed " + isClosed
                + ", filled " + isFilled + ", checked in " + checked + ", all in "
                + millis(begin));
        if (isFilled) {
            onChanged();
        }
    }

    /** The note has something new from here. */
    private void onChanged() {
        mainThread.post(tool::updateWritable);
        worker.removeCallbacks(save);
        worker.postDelayed(save, SAVE_DELAY);
    }

    /**
     * The note app keeps what plugins add in memory only. When the host dies it opens the note
     * again, which loses the lines unless the note was saved.
     */
    private void saveNote() throws Exception {
        long begin = System.nanoTime();
        host.saveNote();
        Log.i(TAG, "saved in " + millis(begin));
    }

    private static String millis(long begin) {
        return (System.nanoTime() - begin) / 10_000 / 100.0 + " ms";
    }
}
