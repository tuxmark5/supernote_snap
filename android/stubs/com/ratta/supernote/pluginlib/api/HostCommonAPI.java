package com.ratta.supernote.pluginlib.api;

import com.facebook.react.bridge.ReadableArray;
import com.ratta.supernote.plugincommon.error.PluginException;
import com.ratta.supernote.pluginlib.callback.PermissionRequestCallback;
import com.ratta.supernote.pluginlib.callback.RequestHostCallback;
import com.ratta.supernote.pluginlib.core.PluginAppAPI;
import java.util.List;

public abstract class HostCommonAPI {
    public static HostCommonAPI getInstance() { throw new AssertionError(); }
    public abstract void batchUpdatePageElements(PluginAppAPI app, List<Integer> delete,
            ReadableArray insert, int page, Integer layer, RequestHostCallback callback);
    public abstract void generateNoteTemplatePng(PluginAppAPI app, String note, int page, String png,
            RequestHostCallback callback);
    public abstract void getCurrentFilePath(PluginAppAPI app, RequestHostCallback callback);
    public abstract void getCurrentPageNum(PluginAppAPI app, RequestHostCallback callback);
    public abstract void saveCurrentNote(PluginAppAPI app, RequestHostCallback callback);
    public abstract void registerPenUpListener(PluginAppAPI app, double id, String event, int order)
            throws Throwable;
    public abstract int hasPermission(PluginAppAPI app, String permission) throws PluginException;
    public abstract void requestPermission(PluginAppAPI app, String permission, String description,
            PermissionRequestCallback callback);
}
