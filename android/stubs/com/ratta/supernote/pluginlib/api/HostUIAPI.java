package com.ratta.supernote.pluginlib.api;

import android.content.Context;
import com.ratta.supernote.pluginlib.callback.RattaDialogListener;

public abstract class HostUIAPI {
    public static HostUIAPI getInstance() { throw new AssertionError(); }
    public abstract void showRattaDialog(Context context, String text, String left, String right,
            boolean success, RattaDialogListener listener);
}
