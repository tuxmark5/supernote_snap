package dev.linesnap;

import com.facebook.react.bridge.ReactApplicationContext;
import com.facebook.react.bridge.ReactContextBaseJavaModule;

/** Starts and stops the plugin along with React Native; there is nothing in here for JS. */
public final class SnapModule extends ReactContextBaseJavaModule {
    private Plugin plugin;

    public SnapModule(ReactApplicationContext context) {
        super(context);
    }

    @Override
    public String getName() {
        return "LineSnap";
    }

    @Override
    public void initialize() {
        plugin = new Plugin(getReactApplicationContext());
        plugin.start();
    }

    @Override
    public void invalidate() {
        if (plugin != null) {
            plugin.stop();
        }
        super.invalidate();
    }
}
