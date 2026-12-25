package com.ratta.supernote.pluginlib.callback;

import com.ratta.supernote.plugincommon.error.PluginException;

public interface PermissionRequestCallback {
    void onResult(int result);
    void onError(PluginException error);
}
