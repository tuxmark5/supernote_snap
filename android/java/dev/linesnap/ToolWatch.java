package dev.linesnap;

import android.util.Log;
import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStreamReader;

/**
 * Follows which tool of the note app is selected. Plugins cannot ask for it, but the note app logs
 * each time that it tells the system, also for tools that the side slider selects for a moment.
 */
final class ToolWatch {
    private static final String TAG = "HandWriteClient";
    /** How long to wait before reading the log again if that ended, in milliseconds. */
    private static final int RETRY_INTERVAL = 5000;

    enum Tool { PEN, ERASER, LASSO }

    interface Listener {
        /** On a thread of its own. Not called for the pen if that is what it begins with. */
        void onTool(Tool tool);
    }

    private final Listener listener;
    private Tool tool = Tool.PEN;
    // For any thread.
    private volatile boolean isStopped;
    private volatile Process process;

    ToolWatch(Listener listener) {
        this.listener = listener;
    }

    void start() {
        Thread thread = new Thread(this::follow, Plugin.TAG + "-tool");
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
                Thread.sleep(RETRY_INTERVAL);
            } catch (IOException error) {
                if (!isStopped) {
                    Log.e(Plugin.TAG, "cannot tell the tool", error);
                    return;
                }
            } catch (InterruptedException interrupted) {
                return;
            }
        }
    }

    private void read() throws IOException {
        // What is there already has the tool to begin with.
        process = new ProcessBuilder("logcat", "-b", "main", "-v", "raw", "-s", TAG + ":I")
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
                line = lines.readLine();
            }
        }
    }

    /** What a line of the log says, or `null` if that is something else. */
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
