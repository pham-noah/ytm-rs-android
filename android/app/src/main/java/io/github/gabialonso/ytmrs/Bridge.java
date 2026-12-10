package io.github.gabialonso.ytmrs;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.os.Handler;
import android.os.Looper;
import android.webkit.CookieManager;
import android.webkit.WebStorage;

import java.lang.ref.WeakReference;

/**
 * The JNI bridge. Rust calls the static methods below from its own threads (see
 * src/android/mod.rs); the native methods are implemented in Rust.
 */
public final class Bridge {
    private static Context app;
    private static WeakReference<Activity> activity = new WeakReference<>(null);
    private static final Handler main = new Handler(Looper.getMainLooper());
    private static TextInput textInput;
    private static boolean visible;

    private Bridge() {}

    static void attach(Activity a) {
        app = a.getApplicationContext();
        activity = new WeakReference<>(a);
        Player.get(app);
    }

    static void detach(Activity a) {
        if (activity.get() == a) activity = new WeakReference<>(null);
    }

    /** The app's activity while it's on screen, else null. */
    static Activity visibleActivity() {
        return visible ? activity.get() : null;
    }

    static void setVisible(boolean v) {
        visible = v;
        onVisible(v);
    }

    static void setTextInput(TextInput t) {
        textInput = t;
    }

    // ------------------------------------------------------------ Rust → Java

    /**
     * A tick under the finger, where the phone can give one: a hold that opens a menu, a pull
     * that starts a refresh, a row picked up to be moved (the numbers are Rust's Buzz). Which
     * of Android's kinds each one gets is the only decision here; the phone's own haptics
     * setting decides whether anything is felt at all.
     */
    public static void haptic(int buzz) {
        main.post(() -> {
            Activity a = visibleActivity();
            if (a == null) return;
            int kind;
            if (buzz == 1) kind = android.view.HapticFeedbackConstants.LONG_PRESS;
            else if (buzz == 2) kind = android.view.HapticFeedbackConstants.CONTEXT_CLICK;
            else kind = android.view.HapticFeedbackConstants.VIRTUAL_KEY;
            a.getWindow().getDecorView().performHapticFeedback(kind);
        });
    }

    /** Show Google's sign-in page; the result comes back through onLoginResult. */
    public static void startLogin(String url) {
        main.post(() -> {
            Activity a = activity.get();
            Context c = a != null ? a : app;
            Intent i = new Intent(c, LoginActivity.class).putExtra(LoginActivity.EXTRA_URL, url);
            if (a == null) i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            c.startActivity(i);
        });
    }

    /** Forget the WebView's session (sign-out, and right after a sign-in). */
    public static void clearCookies() {
        main.post(() -> {
            CookieManager.getInstance().removeAllCookies(null);
            CookieManager.getInstance().flush();
            WebStorage.getInstance().deleteAllData();
        });
    }

    /** The song for the lock screen and notification. {@code cover}: a URL or a file path. */
    public static void setTrack(String title, String artist, String album, String cover, long durationMs) {
        main.post(() -> Player.get(app).setTrack(title, artist, album, cover, durationMs));
    }

    /**
     * {@code playing}: playing or about to (buffering); {@code moving}: sound is coming out,
     * so the position advances from {@code positionMs}.
     */
    public static void setState(boolean playing, boolean moving, long positionMs) {
        main.post(() -> Player.get(app).setState(playing, moving, positionMs));
    }

    /** Run the lyrics API's challenge page; the token comes back through onTurnstileResult. */
    public static void startTurnstile(String url) {
        main.post(() -> Turnstile.start(app, url));
    }

    /**
     * Hand a downloaded APK to the system installer, which asks the user and then
     * replaces this app (only a build signed with its key is accepted). A session rather
     * than a file:// intent, so no FileProvider and no exposed path is involved.
     */
    public static void installApk(String path) {
            main.post(() -> {
                try {
                    // What the last attempt answered is about a build this one replaces.
                    new java.io.File(app.getFilesDir(), "install-result.txt").delete();
                java.io.File apk = new java.io.File(path);
                android.content.pm.PackageInstaller installer = app.getPackageManager().getPackageInstaller();
                android.content.pm.PackageInstaller.SessionParams params =
                        new android.content.pm.PackageInstaller.SessionParams(
                                android.content.pm.PackageInstaller.SessionParams.MODE_FULL_INSTALL);
                int id = installer.createSession(params);
                try (android.content.pm.PackageInstaller.Session session = installer.openSession(id)) {
                    try (java.io.OutputStream out = session.openWrite("base.apk", 0, apk.length());
                         java.io.FileInputStream in = new java.io.FileInputStream(apk)) {
                        byte[] buf = new byte[64 * 1024];
                        int n;
                        while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
                        session.fsync(out);
                    }
                    Intent result = new Intent(InstallReceiver.ACTION)
                            .setPackage(app.getPackageName());
                    android.app.PendingIntent pending = android.app.PendingIntent.getBroadcast(
                            app, 0, result, android.app.PendingIntent.FLAG_UPDATE_CURRENT
                                    | android.app.PendingIntent.FLAG_MUTABLE);
                    session.commit(pending.getIntentSender());
                }
                android.util.Log.i("ytm-rs", "install: session " + id + " committed for " + path);
            } catch (Exception e) {
                android.util.Log.e("ytm-rs", "install: " + e, e);
            }
        });
    }

    /** Put text on the clipboard (Android says so itself). */
    public static void copyText(String text) {
        main.post(() -> app.getSystemService(android.content.ClipboardManager.class)
                .setPrimaryClip(android.content.ClipData.newPlainText("ytm-rs", text)));
    }

    /** Show the keyboard (an egui text field has focus) or hide it. */
    public static void setKeyboard(boolean show) {
        main.post(() -> {
            if (textInput != null) textInput.show(show);
        });
    }

    /**
     * Open a link in whatever the phone uses for it: the browser for a page, YouTube for a
     * video. Android has no browser of its own, so this hands the URL to the system's.
     */
    public static void openUrl(String url) {
        main.post(() -> {
            Activity a = activity.get();
            Context c = a != null ? a : app;
            Intent i = new Intent(Intent.ACTION_VIEW, android.net.Uri.parse(url));
            if (a == null) i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            c.startActivity(i);
        });
    }

    /** The up-next list the media browser (Android Auto, Wear, a car) shows, as JSON. */
    public static void setQueue(String json) {
        main.post(() -> PlaybackService.setQueue(json));
    }

    /**
     * Upload music: the phone's own file picker, with multiple choice. What is picked is
     * copied into the app and handed back through {@link MainActivity#onActivityResult}.
     */
    public static void pickUploads() {
        main.post(() -> {
            Activity a = activity.get();
            if (a instanceof MainActivity) ((MainActivity) a).pickUploads();
        });
    }

    /** Take the songs already in a folder of the phone's own: the system's folder picker. */
    public static void pickFolder() {
        main.post(() -> {
            Activity a = activity.get();
            if (a instanceof MainActivity) ((MainActivity) a).pickFolder();
        });
    }

    // ------------------------------------------------------------ Java → Rust

    /** Files the picker copied for upload, `|`-separated. */
    static native void onPickedUploads(String paths);

    /** A link the app was opened with: shared into it, or clicked anywhere. */
    static native void onLink(String url);

    /** A launcher shortcut: "search", "downloads", "liked" or "resume". */
    static native void onShortcut(String target);

    /** A song picked in the browser's up-next tree: its index in the queue. */
    static native void onQueuePlay(int index);

    static final int LOGIN_OK = 0, LOGIN_CANCELLED = 1, LOGIN_FAILED = 2;

    static native void onLoginResult(int status, String value);

    static final int CMD_PLAY = 0, CMD_PAUSE = 1, CMD_TOGGLE = 2, CMD_NEXT = 3, CMD_PREVIOUS = 4,
            CMD_STOP = 5, CMD_SEEK = 6;

    static native void onMediaCommand(int cmd, long arg);

    static native void onVisible(boolean visible);

    /** The system's Back, in the app; false when there's nowhere back to go. */
    static native boolean onBack();

    /** Stop playback before the process is killed (swiped from Recents). */
    static native void onClosing();

    static final int KEY_BACKSPACE = 0, KEY_ENTER = 1, KEY_DELETE = 2;

    static native void onTurnstileResult(boolean ok, String value);

    static native void onText(String text);

    static native void onKeyboardHidden();

    static native void onKey(int key);

    /** The safe area's margins, in pixels. */
    static native void onInsets(int left, int top, int right, int bottom);

    /** The phone's text size: 1.0 at the default, larger when it's been turned up. */
    static native void onFontScale(float scale);
}
