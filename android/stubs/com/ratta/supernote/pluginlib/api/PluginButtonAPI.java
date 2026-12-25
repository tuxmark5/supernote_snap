package com.ratta.supernote.pluginlib.api;

import com.facebook.react.bridge.Promise;
import com.facebook.react.bridge.ReadableArray;
import com.facebook.react.bridge.ReadableMap;
import com.ratta.supernote.pluginlib.core.PluginAppAPI;

public abstract class PluginButtonAPI {
    public static PluginButtonAPI getInstance() { throw new AssertionError(); }
    public abstract void registerButton(PluginAppAPI app, double type, ReadableArray apps,
            ReadableMap button, Promise promise);
}
