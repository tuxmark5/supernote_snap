package com.ratta.supernote.pluginlib.core;

import com.facebook.react.bridge.WritableMap;
import com.ratta.supernote.plugincommon.data.common.trail.Element;

public abstract class PluginAppAPI {
    public abstract void addTrail(Element element);
    public abstract Element getTrail(String uuid);
    public abstract void removeTrail(String uuid);
    public abstract WritableMap trail2Map(Element element);
    public abstract String getPluginPath();
    public abstract void onMounted();
    public abstract void onPluginLifeState(int state);
    public abstract void reportSdkVersion(String version);
}
