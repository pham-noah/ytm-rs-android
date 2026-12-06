package io.github.gabialonso.ytmrs;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageInstaller;

/**
 * The installer's answer to the session {@link Bridge#installApk} committed: signed
 * straight away when it replaces this app, an error when it won't (a build signed with
 * another key, a package the phone rejects).
 */
public final class InstallReceiver extends BroadcastReceiver {
    static final String ACTION = "io.github.gabialonso.ytmrs.INSTALL_RESULT";

    @Override
    public void onReceive(Context context, Intent intent) {
        int status = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE);
        String message = intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE);
        android.util.Log.i("ytm-rs", "install: " + status + " " + message);
        // The app reads this back and says so in Settings: a session that Android refuses
        // otherwise ends with the app still running and no word about it.
        try (java.io.FileWriter w = new java.io.FileWriter(new java.io.File(context.getFilesDir(), "install-result.txt"))) {
            w.write(status + " " + (message == null ? "" : message));
        } catch (java.io.IOException e) {
            android.util.Log.e("ytm-rs", "install: could not record the result: " + e);
        }
        // The installer asks with an intent of its own: it's the app's job to start it.
        if (status == PackageInstaller.STATUS_PENDING_USER_ACTION) {
            Intent ask = intent.getParcelableExtra(Intent.EXTRA_INTENT);
            if (ask != null) {
                ask.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                context.startActivity(ask);
            } else {
                android.util.Log.e("ytm-rs", "install: user action asked for, no intent");
            }
        }
    }
}
