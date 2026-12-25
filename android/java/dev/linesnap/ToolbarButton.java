package dev.linesnap;

import android.graphics.Bitmap;
import android.util.Log;
import com.facebook.react.bridge.Arguments;
import com.facebook.react.bridge.PromiseImpl;
import com.facebook.react.bridge.WritableArray;
import com.facebook.react.bridge.WritableMap;
import com.ratta.supernote.pluginlib.api.PluginButtonAPI;
import com.ratta.supernote.pluginlib.core.PluginAppAPI;
import java.io.IOException;
import java.io.OutputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.nio.file.StandardCopyOption;
import java.util.Arrays;

/** The button in the toolbar, whose icon shows the settings. */
final class ToolbarButton {
    static final int ID = 100;
    /** The files that the button is registered with in turn. */
    private static final String[] ICONS = {"icon.png", "icon_2.png"};
    private static final int SIDE_BUTTON = 1;

    private final PluginAppAPI app;
    private int icon;

    ToolbarButton(PluginAppAPI app) {
        this.app = app;
    }

    /**
     * Shows the settings. A new path makes the note app redraw its toolbar, but there it reads the
     * path that it already had, so all files get the icon. `modifyButton` would not redraw at all.
     */
    void show(int settings) throws IOException {
        Path folder = Paths.get(app.getPluginPath());
        Bitmap picture = Popover.toBitmap(Snapper.icon(settings), Snapper.ICON_SIZE);
        for (String file : ICONS) {
            Path copy = folder.resolve(file + ".new");
            try (OutputStream out = Files.newOutputStream(copy)) {
                picture.compress(Bitmap.CompressFormat.PNG, 100, out);
            }
            Files.move(copy, folder.resolve(file), StandardCopyOption.REPLACE_EXISTING);
        }
        icon = (icon + 1) % ICONS.length;

        WritableMap button = Arguments.createMap();
        button.putInt("id", ID);
        button.putString("name", "Line Snap");
        button.putString("icon", folder.resolve(ICONS[icon]).toString());
        button.putInt("showType", 0);

        WritableArray apps = Arguments.createArray();
        apps.pushString("NOTE");

        PromiseImpl result = new PromiseImpl(
                done -> {},
                error -> Log.e(Plugin.TAG, "no button: " + Arrays.toString(error)));
        PluginButtonAPI.getInstance().registerButton(app, SIDE_BUTTON, apps, button, result);
    }
}
