package com.ratta.supernote.pluginlib.api;

import com.facebook.react.bridge.ReadableMap;
import com.ratta.supernote.plugincommon.error.PluginException;
import com.ratta.supernote.pluginlib.callback.PermissionRequestCallback;
import com.ratta.supernote.pluginlib.callback.RequestHostCallback;
import com.ratta.supernote.pluginlib.core.PluginAppAPI;

public abstract class HostCommonAPI {
    public static HostCommonAPI getInstance() { throw new AssertionError(); }
    public abstract void getPenInfo(PluginAppAPI app, RequestHostCallback callback);
    public abstract void getCurrentFilePath(PluginAppAPI app, RequestHostCallback callback);
    public abstract void getCurrentPageNum(PluginAppAPI app, RequestHostCallback callback);
    public abstract void getNotePageTemplate(PluginAppAPI app, String path, int page,
            RequestHostCallback callback);
    public abstract void fillRegionByPoint(PluginAppAPI app, ReadableMap point, int color,
            RequestHostCallback callback);
    public abstract void insertGeometry(PluginAppAPI app, ReadableMap geometry,
            RequestHostCallback callback);
    public abstract void getLassoRect(PluginAppAPI app, RequestHostCallback callback);
    public abstract void getLassoGeometries(PluginAppAPI app, RequestHostCallback callback);
    public abstract void resizeLassoRect(PluginAppAPI app, ReadableMap rect, Integer degrees,
            RequestHostCallback callback);
    public abstract void saveCurrentNote(PluginAppAPI app, RequestHostCallback callback);
    public abstract void registerPenUpListener(PluginAppAPI app, double id, String event, int order)
            throws Throwable;
    public abstract int hasPermission(PluginAppAPI app, String permission) throws PluginException;
    public abstract void requestPermission(PluginAppAPI app, String permission, String description,
            PermissionRequestCallback callback);
}
