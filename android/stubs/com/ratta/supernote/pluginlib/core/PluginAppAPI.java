package com.ratta.supernote.pluginlib.core;

public abstract class PluginAppAPI {
    public abstract void removeTrail(String uuid);
    public abstract String getPluginPath();
    public abstract void onMounted();
    public abstract void onPluginLifeState(int state);
    public abstract void reportSdkVersion(String version);
}
