package io.github.gabialonso.ytmrs;

import android.content.ComponentName;
import android.content.Context;
import android.media.browse.MediaBrowser;
import android.media.browse.MediaBrowser.MediaItem;
import android.media.session.MediaController;
import android.util.Log;

import java.util.List;

/**
 * A client of the app's own media browser — what a car's screen, a watch or Android Auto
 * sees as "up next". Nothing on an emulator browses it, so this reads the tree itself and
 * says what came back in logcat:
 *
 * <pre>
 * adb shell am start -n io.github.gabialonso.ytmrs/.MainActivity -a io.github.gabialonso.ytmrs.PROBE
 * </pre>
 */
@SuppressWarnings("deprecation") // android.media.browse has no framework replacement.
final class BrowserProbe {
    private static final String TAG = "ytm-rs";

    static final String ACTION = "io.github.gabialonso.ytmrs.PROBE";

    private BrowserProbe() {}

    // Held: a MediaBrowser with no strong reference is collected and its connection closes
    // before the children ever arrive.
    private static MediaBrowser kept;
    private static MediaController controller;
    // A subscription callback nobody holds is collected and its answers go nowhere.
    private static final java.util.List<Object> held = new java.util.ArrayList<>();

    static void run(Context ctx) {
        Context app = ctx.getApplicationContext();
        // The callback fires after the constructor returns, but `browser` isn't a final field
        // to Java's eye: the array is, and by the time it's called it's holding the browser.
        MediaBrowser[] holder = new MediaBrowser[1];
        holder[0] = new MediaBrowser(app, new ComponentName(app, PlaybackService.class), new MediaBrowser.ConnectionCallback() {
            @Override
            public void onConnected() {
                MediaBrowser browser = holder[0];
                Log.i(TAG, "probe: connected, root=" + browser.getRoot());
                MediaController made = browser.getSessionToken() == null ? null : new MediaController(app, browser.getSessionToken());
                controller = made;
                MediaController.TransportControls transport = controller == null ? null : controller.getTransportControls();
                children(browser, PlaybackService.NODE_ROOT, null);
                children(browser, PlaybackService.NODE_QUEUE, transport);
            }

            @Override
            public void onConnectionFailed() {
                Log.w(TAG, "probe: could not connect to the app's own browser");
            }
        }, null);
        holder[0].connect();
        kept = holder[0];
    }

    private static void children(MediaBrowser browser, String parent, MediaController.TransportControls transport) {
        // A plain bundle: subscribe refuses null options.
        MediaBrowser.SubscriptionCallback callback = new MediaBrowser.SubscriptionCallback() {
            @Override
            public void onChildrenLoaded(String parentId, List<MediaItem> items) {
                Log.i(TAG, "probe: " + parentId + " has " + items.size());
                for (MediaItem item : items) {
                    CharSequence title = item.getDescription().getTitle();
                    CharSequence subtitle = item.getDescription().getSubtitle();
                    Log.i(TAG, "probe:   " + item.getMediaId() + " | " + title + " | " + subtitle + " | " + (item.isPlayable() ? "play" : "browse"));
                }
                // A pick, as a car sends one: the second row of up next.
                if (transport != null && items.size() > 1) {
                    String id = items.get(1).getMediaId();
                    transport.playFromMediaId(id, null);
                    Log.i(TAG, "probe: playFromMediaId " + id);
                }
            }

            @Override
            public void onError(String parentId) {
                Log.w(TAG, "probe: " + parentId + " failed");
            }

            // The framework calls this one when options were given; the short one alone is
            // never reached.
            @Override
            public void onChildrenLoaded(String parentId, List<MediaItem> items, android.os.Bundle options) {
                onChildrenLoaded(parentId, items);
            }
        };
        held.add(callback);
        browser.subscribe(parent, new android.os.Bundle(), callback);
    }
}
