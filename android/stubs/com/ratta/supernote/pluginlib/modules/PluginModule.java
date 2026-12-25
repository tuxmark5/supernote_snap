package com.ratta.supernote.pluginlib.modules;

import com.facebook.react.bridge.ReactApplicationContext;
import com.facebook.react.bridge.ReactContextBaseJavaModule;
import com.facebook.react.module.annotations.ReactModule;
import com.ratta.supernote.pluginlib.core.PluginAppAPI;

@ReactModule(name = "NativePluginManager")
public class PluginModule extends ReactContextBaseJavaModule {
    public PluginModule(ReactApplicationContext context, PluginAppAPI app) { super(context); }
    @Override public String getName() { throw new AssertionError(); }
    public PluginAppAPI getPluginApp() { throw new AssertionError(); }
    public void sendData2RN(String event, Object data) { throw new AssertionError(); }
}
