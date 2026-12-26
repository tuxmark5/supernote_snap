package dev.linesnap;

import android.os.SystemClock;
import android.util.Log;
import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStreamReader;
import java.util.Arrays;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * Follows which tool of the note app is selected, and which part of the page it shows. Plugins
 * cannot ask for either, but the note app logs each time that it tells the system, also for tools
 * that the side slider selects for a moment.
 */
final class NoteLog {
    private static final String TAG = "HandWriteClient";
    /** The kind of view, and how far the page was moved to the left and up. */
    private static final Pattern VIEW = Pattern.compile(
            ": sendAddressRecognitionMode: value: (\\d+) +point: +Point\\((\\d+), (\\d+)\\)");
    /** How long to wait before reading the log again if that ended, in milliseconds. */
    private static final int RETRY_INTERVAL = 5000;

    enum Tool { PEN, ERASER, LASSO }

    interface Listener {
        /** On a thread of its own. Not called for the pen if that is what it begins with. */
        void onTool(Tool tool);

        /** The same thread. Takes what `Snapper.view` does. */
        void onView(int mode, int x, int y);
    }

    private final Listener listener;
    private Tool tool = Tool.PEN;
    private int[] view = {};
    // For any thread.
    private volatile boolean isStopped;
    private volatile Process process;

    NoteLog(Listener listener) {
        this.listener = listener;
    }

    void start() {
        Thread thread = new Thread(this::follow, Plugin.TAG + "-log");
        thread.setDaemon(true);
        thread.start();
    }

    void stop() {
        isStopped = true;
        Process process = this.process;
        if (process != null) {
            process.destroy();
        }
    }

    private void follow() {
        while (!isStopped) {
            try {
                read();
                Log.i(Plugin.TAG, "the log ended");
            } catch (IOException error) {
                if (!isStopped) {
                    Log.e(Plugin.TAG, "cannot read the log", error);
                }
            }
            SystemClock.sleep(RETRY_INTERVAL);
        }
    }

    private void read() throws IOException {
        // What is there already has the state to begin with.
        process = new ProcessBuilder("logcat", "-b", "main", "-v", "raw", "-s", TAG + ":D")
                .redirectErrorStream(true).start();
        if (isStopped) {
            process.destroy();
        }
        try (BufferedReader lines =
                new BufferedReader(new InputStreamReader(process.getInputStream()))) {
            String line = lines.readLine();
            while (line != null) {
                Tool next = toTool(line);
                if (next != null && next != tool) {
                    tool = next;
                    listener.onTool(next);
                }
                Matcher match = VIEW.matcher(line);
                if (match.find()) {
                    setView(Integer.parseInt(match.group(1)), Integer.parseInt(match.group(2)),
                            Integer.parseInt(match.group(3)));
                }
                line = lines.readLine();
            }
        }
    }

    private void setView(int... next) {
        if (!Arrays.equals(next, view)) {
            view = next;
            listener.onView(next[0], next[1], next[2]);
        }
    }

    /** The tool that a line of the log is about, or `null` if that is something else. */
    private static Tool toTool(String line) {
        if (line.contains(": sendPenInfo")) {
            return Tool.PEN;
        } else if (line.contains(": sendRegionInfo")) {
            return Tool.LASSO;
        } else if (line.contains(": sendEraserInfo")
                || line.contains(": sendRecognitionEraserInfo")) {
            // Others are about the buttons of pens, whatever the tool.
            return Tool.ERASER;
        }
        return null;
    }
}
