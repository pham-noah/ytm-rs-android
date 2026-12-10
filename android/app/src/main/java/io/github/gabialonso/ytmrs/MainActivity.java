package io.github.gabialonso.ytmrs;

import android.app.NativeActivity;
import android.app.NotificationManager;
import android.content.Intent;
import android.graphics.Insets;
import android.os.Bundle;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.window.OnBackInvokedDispatcher;

/**
 * The egui app. NativeActivity loads libytm_rs.so and runs its {@code android_main} on a
 * thread of its own; this subclass tells Rust when the app is on screen and keeps the
 * player alive across Back.
 */
public class MainActivity extends NativeActivity {
    static {
        // Loaded here too (not only by NativeActivity's dlopen) so the JVM finds the
        // Bridge's native methods.
        System.loadLibrary("ytm_rs");
    }

    /** The action {@code res/xml/shortcuts.xml}'s intents carry, with a {@code target}. */
    public static final String SHORTCUT = "io.github.gabialonso.ytmrs.SHORTCUT";

    private boolean imeShown;
    /** What the last intent opened, so a re-delivered one (a rotation, a re-create) is not. */
    private String opened;

    /**
     * The app opened with something: a link shared into it from another app, a
     * {@code music.youtube.com} link clicked somewhere, or a launcher shortcut. Rust
     * takes it from here — the queue it lands in is read when the window draws, so it
     * works before the first frame.
     */
    private void open(Intent intent) {
        if (intent == null) return;
        String action = intent.getAction();
        if (BrowserProbe.ACTION.equals(action)) {
            // `adb shell am start … -a io.github.gabialonso.ytmrs.PROBE`: read the media
            // browser's tree from this app, as a car would (see BrowserProbe).
            BrowserProbe.run(this);
            return;
        }
        String target = null;
        if (SHORTCUT.equals(action)) {
            target = intent.getStringExtra("target");
            if (target != null) {
                if (target.equals(opened)) return;
                opened = target;
                Bridge.onShortcut(target);
            }
            return;
        }
        String text = null;
        if (Intent.ACTION_VIEW.equals(action) && intent.getData() != null) {
            text = intent.getData().toString();
        } else if (Intent.ACTION_SEND.equals(action)) {
            // "Share to ytm-rs" from YouTube Music (or any app) carries the link as text,
            // often with words around it: Rust takes the first link it finds.
            CharSequence shared = intent.getCharSequenceExtra(Intent.EXTRA_TEXT);
            if (shared == null) shared = intent.getStringExtra(Intent.EXTRA_SUBJECT);
            if (shared != null) text = shared.toString();
        }
        if (text != null && !text.isEmpty() && !text.equals(opened)) {
            opened = text;
            Bridge.onLink(text);
        }
    }

    @Override
    public void onBackPressed() {
        // The dispatcher below is the modern path; this is what a system that hands Back to
        // the activity instead would call, and without it Back would close the player.
        if (!Bridge.onBack()) moveTaskToBack(true);
    }

    @Override
    public void onConfigurationChanged(android.content.res.Configuration c) {
        super.onConfigurationChanged(c);
        // The text size in Settings, applied as the app's own scale.
        Bridge.onFontScale(c.fontScale);
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Bridge.attach(this);
        super.onCreate(savedInstanceState);
        TextInput text = new TextInput(this);
        addContentView(text, new ViewGroup.LayoutParams(1, 1));
        Bridge.setTextInput(text);
        // The safe area: system bars, the camera cutout, and the keyboard when it's up.
        getWindow().getDecorView().setOnApplyWindowInsetsListener((v, insets) -> {
            Insets i = insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime());
            Bridge.onInsets(i.left, i.top, i.right, i.bottom);
            // Closed by Back or its own button: the text field lets go too.
            boolean ime = insets.isVisible(WindowInsets.Type.ime());
            if (imeShown && !ime) Bridge.onKeyboardHidden();
            imeShown = ime;
            return v.onApplyWindowInsets(insets);
        });
        // Back goes back in the app; with nowhere left it leaves as Home does (finishing
        // the activity would end the player).
        getOnBackInvokedDispatcher().registerOnBackInvokedCallback(OnBackInvokedDispatcher.PRIORITY_DEFAULT, () -> {
            if (!Bridge.onBack()) moveTaskToBack(true);
        });
        Bridge.onFontScale(getResources().getConfiguration().fontScale);
        open(getIntent());
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        // singleTask: a link shared or clicked while the app is alive arrives here.
        setIntent(intent);
        open(intent);
    }

    private static final int PICK_UPLOADS = 41, PICK_FOLDER = 42;

    /** Where music taken from the phone is copied: the app's own storage. */
    private java.io.File songDir() {
        java.io.File dir = new java.io.File(getFilesDir(), "uploads");
        dir.mkdirs();
        java.io.File[] old = dir.listFiles();
        if (old != null) {
            for (java.io.File f : old) {
                // Copies from earlier picks: whatever took them has long read them.
                if (System.currentTimeMillis() - f.lastModified() > 24L * 3600 * 1000) f.delete();
            }
        }
        return dir;
    }

    /** Upload music on the phone: pick audio files, copy them in, hand them to Rust. */
    void pickUploads() {
        Intent i = new Intent(Intent.ACTION_OPEN_DOCUMENT);
        i.addCategory(Intent.CATEGORY_OPENABLE);
        i.setType("audio/*");
        i.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true);
        startActivityForResult(i, PICK_UPLOADS);
    }

    /** Take the songs already in a folder of the phone's own: pick the folder, then its files. */
    void pickFolder() {
        Intent i = new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE);
        i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION);
        startActivityForResult(i, PICK_FOLDER);
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        if (data == null) return;
        if (request == PICK_UPLOADS) {
            java.util.List<android.net.Uri> uris = new java.util.ArrayList<>();
            if (data.getClipData() != null) {
                for (int n = 0; n < data.getClipData().getItemCount(); n++) uris.add(data.getClipData().getItemAt(n).getUri());
            } else if (data.getData() != null) {
                uris.add(data.getData());
            }
            copy(uris);
        } else if (request == PICK_FOLDER && data.getData() != null) {
            takeFolder(data.getData());
        }
    }

    /** Every audio file in a folder tree, copied in as picked files are; off the UI thread. */
    private void takeFolder(android.net.Uri tree) {
        try {
            getContentResolver().takePersistableUriPermission(tree, Intent.FLAG_GRANT_READ_URI_PERMISSION);
        } catch (Exception ignored) {
            // A folder granted for this session only is still enough to read it now.
        }
        new Thread(() -> {
            java.util.List<android.net.Uri> audio = new java.util.ArrayList<>();
            walk(tree, android.provider.DocumentsContract.getTreeDocumentId(tree), audio, 0);
            android.util.Log.i("ytm-rs", "folder: " + audio.size() + " song(s) in it");
            copyInto(audio);
        }, "folder-picker").start();
    }

    /** The audio documents under `docId`, a few folders deep, up to a couple of thousand. */
    private void walk(android.net.Uri tree, String docId, java.util.List<android.net.Uri> out, int depth) {
        if (depth > 6 || out.size() >= 2000) return;
        android.net.Uri kids = android.provider.DocumentsContract.buildChildDocumentsUriUsingTree(tree, docId);
        String[] columns = {
                android.provider.DocumentsContract.Document.COLUMN_DOCUMENT_ID,
                android.provider.DocumentsContract.Document.COLUMN_DISPLAY_NAME,
                android.provider.DocumentsContract.Document.COLUMN_MIME_TYPE };
        try (android.database.Cursor c = getContentResolver().query(kids, columns, null, null, null)) {
            while (c != null && c.moveToNext()) {
                String id = c.getString(0), name = c.getString(1), mime = c.getString(2);
                if (android.provider.DocumentsContract.Document.MIME_TYPE_DIR.equals(mime)) {
                    walk(tree, id, out, depth + 1);
                } else if (isAudio(name, mime)) {
                    out.add(android.provider.DocumentsContract.buildDocumentUriUsingTree(tree, id));
                }
            }
        } catch (Exception e) {
            android.util.Log.w("ytm-rs", "folder: " + docId + " could not be read: " + e);
        }
    }

    private static boolean isAudio(String name, String mime) {
        if (mime != null && mime.startsWith("audio/")) return true;
        if (name == null) return false;
        String n = name.toLowerCase(java.util.Locale.ROOT);
        for (String ext : new String[] { ".mp3", ".m4a", ".flac", ".ogg", ".wma", ".opus", ".aac", ".wav" }) {
            if (n.endsWith(ext)) return true;
        }
        return false;
    }

    /** Copies what was picked off the UI thread; a long file takes a moment. */
    private void copy(java.util.List<android.net.Uri> uris) {
        if (uris.isEmpty()) return;
        new Thread(() -> copyInto(uris), "music-picker").start();
    }

    /** The paths of the copies end up in Rust's hands, which takes them from there. */
    private void copyInto(java.util.List<android.net.Uri> uris) {
        if (uris.isEmpty()) return;
        java.io.File dir = songDir();
        java.util.List<String> paths = new java.util.ArrayList<>();
        for (android.net.Uri uri : uris) {
            // Picking the same folder again shouldn't copy the songs a second time.
            String name = displayName(uri);
            java.io.File same = new java.io.File(dir, name);
            long size = uploadSize(uri);
            if (same.isFile() && (size < 0 || same.length() == size)) {
                paths.add(same.getAbsolutePath());
                continue;
            }
            java.io.File out = unique(dir, name);
            try (java.io.InputStream in = getContentResolver().openInputStream(uri);
                 java.io.OutputStream o = new java.io.FileOutputStream(out)) {
                byte[] buf = new byte[1 << 16];
                int n;
                while ((n = in.read(buf)) > 0) o.write(buf, 0, n);
                paths.add(out.getAbsolutePath());
            } catch (Exception e) {
                android.util.Log.w("ytm-rs", "music: " + uri + " could not be copied: " + e);
                out.delete();
            }
        }
        if (!paths.isEmpty()) Bridge.onPickedUploads(String.join("|", paths));
    }

    /** What the picker calls the file, made safe to write. */
    private String displayName(android.net.Uri uri) {
        String display = null;
        try (android.database.Cursor c = getContentResolver().query(uri, null, null, null, null)) {
            if (c != null && c.moveToFirst()) {
                int col = c.getColumnIndex(android.provider.OpenableColumns.DISPLAY_NAME);
                if (col >= 0) display = c.getString(col);
            }
        } catch (Exception ignored) {
        }
        if (display == null || display.isEmpty()) display = uri.getLastPathSegment();
        if (display == null || display.isEmpty()) display = "song";
        return display.replaceAll("[^A-Za-z0-9._ -]", "_");
    }

    /** The file's size, as the picker reports it: -1 when it doesn't say. */
    private long uploadSize(android.net.Uri uri) {
        try (android.database.Cursor c = getContentResolver().query(uri, null, null, null, null)) {
            if (c != null && c.moveToFirst()) {
                int col = c.getColumnIndex(android.provider.OpenableColumns.SIZE);
                if (col >= 0 && !c.isNull(col)) return c.getLong(col);
            }
        } catch (Exception ignored) {
        }
        return -1;
    }

    /** A name no copy in the folder is using yet. */
    private java.io.File unique(java.io.File dir, String display) {
        String base = display, ext = "";
        int dot = display.lastIndexOf('.');
        if (dot > 0) {
            base = display.substring(0, dot);
            ext = display.substring(dot);
        }
        java.io.File f = new java.io.File(dir, display);
        for (int n = 2; f.exists(); n++) f = new java.io.File(dir, base + " " + n + ext);
        return f;
    }

    @Override
    protected void onStart() {
        super.onStart();
        Bridge.setVisible(true);
    }

    @Override
    protected void onStop() {
        Bridge.setVisible(false);
        super.onStop();
    }

    @Override
    protected void onDestroy() {
        Bridge.detach(this);
        super.onDestroy();
        if (isFinishing()) {
            // The app was closed for good (swiped away from Recents, or Back with nowhere
            // left to go). Stop playback in Rust before ending the process.
            Bridge.onClosing();
            Player.get(this).release();
            stopService(new Intent(this, PlaybackService.class));
            getSystemService(NotificationManager.class).cancelAll();
            android.os.Process.killProcess(android.os.Process.myPid());
        }
    }
}
