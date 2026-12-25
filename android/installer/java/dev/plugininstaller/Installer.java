package dev.plugininstaller;

import android.app.Activity;
import android.app.Instrumentation;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.ServiceConnection;
import android.os.Binder;
import android.os.Bundle;
import android.os.IBinder;
import android.os.Parcel;
import android.os.RemoteException;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;

/**
 * Installs a plugin the way the settings do, for `am instrument -w -e path …`. An app has to do it,
 * as the shell cannot bind to services.
 */
public final class Installer extends Instrumentation {
    private static final String HOST = "com.ratta.supernote.pluginhost";
    private static final String SERVICE = "com.ratta.supernote.plugincorelib.IPluginSetting";
    private static final String CALLBACK =
            "com.ratta.supernote.plugincorelib.callback.IPluginInstallCallback";
    private static final int INSTALL = 1;
    private static final int ON_SUCCESS = 1;
    private static final int ON_FAILED = 2;

    private String path;

    @Override
    public void onCreate(Bundle arguments) {
        path = arguments.getString("path");
        start();
    }

    @Override
    public void onStart() {
        String text;
        try {
            text = install();
        } catch (Exception error) {
            text = "failed: " + error;
        }
        Bundle result = new Bundle();
        result.putString("result", text);
        finish(Activity.RESULT_OK, result);
    }

    private String install() throws Exception {
        CompletableFuture<IBinder> service = new CompletableFuture<>();
        ServiceConnection connection = new ServiceConnection() {
            @Override
            public void onServiceConnected(ComponentName name, IBinder binder) {
                service.complete(binder);
            }

            @Override
            public void onServiceDisconnected(ComponentName name) {}
        };

        Intent intent = new Intent().setClassName(HOST, HOST + ".services.PluginSettingService");
        if (!getContext().bindService(intent, connection, Context.BIND_AUTO_CREATE)) {
            return "failed: no plugin host";
        }

        CompletableFuture<String> result = new CompletableFuture<>();
        Parcel request = Parcel.obtain();
        try {
            IBinder binder = service.get(10, TimeUnit.SECONDS);
            request.writeInterfaceToken(SERVICE);
            request.writeString(path);
            request.writeStrongBinder(new Callback(result));
            binder.transact(INSTALL, request, null, IBinder.FLAG_ONEWAY);
            return result.get(60, TimeUnit.SECONDS);
        } finally {
            request.recycle();
            getContext().unbindService(connection);
        }
    }

    private static final class Callback extends Binder {
        private final CompletableFuture<String> result;

        Callback(CompletableFuture<String> result) {
            this.result = result;
            attachInterface(null, CALLBACK);
        }

        @Override
        protected boolean onTransact(int code, Parcel data, Parcel reply, int flags)
                throws RemoteException {
            if (code != ON_SUCCESS && code != ON_FAILED) {
                return super.onTransact(code, data, reply, flags);
            }
            data.enforceInterface(CALLBACK);
            if (code == ON_SUCCESS) {
                result.complete("installed");
            } else if (data.readInt() == 0) {
                result.complete("failed");
            } else {
                result.complete("failed: " + data.readInt() + " " + data.readString());
            }
            return true;
        }
    }
}
