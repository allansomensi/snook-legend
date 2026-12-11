package app.snooklegend;

import android.Manifest;
import android.app.Activity;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.LocaleList;
import android.system.ErrnoException;
import android.system.Os;
import android.util.Log;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;
import android.view.inputmethod.InputMethodManager;
import android.window.OnBackInvokedDispatcher;

import quad_native.QuadNative;

/**
 * The game's one activity. The game itself is native (libsnooklegend.so,
 * crates/android): miniquad's QuadNative starts it and hands it the
 * surface, the fingers and the keys. The methods below are called by name
 * from Rust (vendor/miniquad/src/native/android.rs and
 * crates/client/src/android.rs): keep their names and signatures.
 */
public final class MainActivity extends Activity {
    static final String TAG = "SnookLegend";

    static {
        System.loadLibrary("snooklegend");
    }

    /** The on-screen keyboard came up (covering `height` pixels of the game's
     *  surface, from its bottom) or went away (crates/android). */
    static native void nativeKeyboardShown(boolean shown, int height);

    /** The game is on the screen, or went to the background (crates/android). */
    static native void nativeForeground(boolean foreground);

    private static final String NOTIFICATION_CHANNEL = "game";
    private static final int NOTIFICATION_ID = 1;
    private static final String PREFS = "app";
    private static final String ASKED_NOTIFICATIONS = "asked_notifications";

    private GameSurface surface;
    private boolean fullscreen;
    private boolean keyboardShown;
    private int keyboardHeight;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        // Where the game keeps its settings and session (the app's own
        // folder, kept until the app is uninstalled), and the language the
        // phone (or this app, Android 13 and later) is set to.
        setEnv("SNOOK_LEGEND_DATA_DIR", getFilesDir().getAbsolutePath());
        LocaleList locales = getResources().getConfiguration().getLocales();
        if (!locales.isEmpty()) {
            setEnv("SNOOK_LEGEND_LOCALE", locales.get(0).toLanguageTag());
        }
        // The screen's density, as Android sizes its own apps by it (it
        // follows the player's "display size" setting too): the game makes
        // its text and buttons as large in millimetres as theirs.
        setEnv("SNOOK_LEGEND_DPI", Integer.toString(getResources().getDisplayMetrics().densityDpi));
        // Who installed the app: Google Play's store, or someone else (an
        // .apk by hand). The game tells the server (the staff's counts).
        setEnv("SNOOK_LEGEND_INSTALLER", installer());
        // (The screen is kept on in a match and while looking for an
        // opponent only: the game asks, see keepScreenOn.)
        // Drawn under a camera cutout too; SafeAreaLayout keeps the game
        // clear of it. From Android 11, "always" (Android 15 deprecates the
        // short edges' mode, and treats it as this one anyway).
        if (Build.VERSION.SDK_INT >= 30) {
            getWindow().getAttributes().layoutInDisplayCutoutMode =
                WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS;
        } else if (Build.VERSION.SDK_INT >= 28) {
            setCutoutShortEdges();
        }
        surface = new GameSurface(this);
        SafeAreaLayout layout = new SafeAreaLayout(this);
        layout.addView(surface, new ViewGroup.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        setContentView(layout);
        if (Build.VERSION.SDK_INT >= 33) {
            // Back (the gesture or the button) goes to the game, which steps
            // back a screen; on the main menu it calls moveToBack.
            getOnBackInvokedDispatcher().registerOnBackInvokedCallback(
                OnBackInvokedDispatcher.PRIORITY_DEFAULT, this::back);
        }
        QuadNative.activityOnCreate(this);
    }

    /** The package that installed this app ("com.android.vending": Google Play), or "". */
    @SuppressWarnings("deprecation")
    private String installer() {
        try {
            String name = Build.VERSION.SDK_INT >= 30
                ? getPackageManager().getInstallSourceInfo(getPackageName()).getInstallingPackageName()
                : getPackageManager().getInstallerPackageName(getPackageName());
            return name == null ? "" : name;
        } catch (Exception e) {
            return "";
        }
    }

    private static void setEnv(String name, String value) {
        try {
            Os.setenv(name, value, true);
        } catch (ErrnoException e) {
            Log.w(TAG, "setenv " + name + ": " + e);
        }
    }

    @Override
    protected void onResume() {
        super.onResume();
        QuadNative.activityOnResume();
        nativeForeground(true);
        if (fullscreen) {
            hideSystemBars();
        }
    }

    @Override
    protected void onPause() {
        super.onPause();
        QuadNative.activityOnPause();
        nativeForeground(false);
    }

    @Override
    protected void onDestroy() {
        super.onDestroy();
        QuadNative.activityOnDestroy();
    }

    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        // A dialog or the notification shade may have shown the bars.
        if (hasFocus && fullscreen) {
            hideSystemBars();
        }
    }

    /** Back before Android 13 (later, the callback registered in onCreate). */
    @Override
    @SuppressWarnings("deprecation")
    public void onBackPressed() {
        back();
    }

    private void back() {
        QuadNative.surfaceOnKeyDown(KeyEvent.KEYCODE_BACK);
        QuadNative.surfaceOnKeyUp(KeyEvent.KEYCODE_BACK);
    }

    /** SafeAreaLayout: the keyboard's state, told to the game when it changes. */
    void keyboardShown(boolean shown, int height) {
        if (shown != keyboardShown || height != keyboardHeight) {
            keyboardShown = shown;
            keyboardHeight = height;
            nativeKeyboardShown(shown, height);
        }
    }

    /** Android 9 and 10: under a cutout on the short edges (the long side
     * held sideways has none). */
    @SuppressWarnings("deprecation")
    private void setCutoutShortEdges() {
        getWindow().getAttributes().layoutInDisplayCutoutMode =
            WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
    }

    @SuppressWarnings("deprecation")
    private void hideSystemBars() {
        View decor = getWindow().getDecorView();
        if (Build.VERSION.SDK_INT >= 30) {
            getWindow().setDecorFitsSystemWindows(false);
            WindowInsetsController c = decor.getWindowInsetsController();
            if (c != null) {
                c.hide(WindowInsets.Type.systemBars());
                c.setSystemBarsBehavior(WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
            }
        } else {
            decor.setSystemUiVisibility(View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                | View.SYSTEM_UI_FLAG_FULLSCREEN
                | View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                | View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN);
        }
    }

    @SuppressWarnings("deprecation")
    private void showSystemBars() {
        View decor = getWindow().getDecorView();
        if (Build.VERSION.SDK_INT >= 30) {
            WindowInsetsController c = decor.getWindowInsetsController();
            if (c != null) {
                c.show(WindowInsets.Type.systemBars());
            }
        } else {
            decor.setSystemUiVisibility(0);
        }
    }

    // ---------------------------------------------------------------
    // Called by miniquad (vendor/miniquad/src/native/android.rs).

    public void setFullScreen(final boolean on) {
        runOnUiThread(() -> {
            fullscreen = on;
            if (on) {
                hideSystemBars();
            } else {
                showSystemBars();
            }
        });
    }

    public void showKeyboard(final boolean show) {
        runOnUiThread(() -> {
            InputMethodManager imm = (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
            if (imm == null) {
                return;
            }
            if (show) {
                surface.requestFocus();
                // A new field: the keyboard forgets what it was composing.
                imm.restartInput(surface);
                imm.showSoftInput(surface, 0);
            } else {
                imm.hideSoftInputFromWindow(surface.getWindowToken(), 0);
            }
        });
    }

    public String getClipboardText() {
        ClipboardManager clipboard = (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
        if (clipboard == null || !clipboard.hasPrimaryClip()) {
            return null;
        }
        ClipData clip = clipboard.getPrimaryClip();
        if (clip == null || clip.getItemCount() < 1) {
            return null;
        }
        CharSequence text = clip.getItemAt(0).coerceToText(this);
        return text == null ? null : text.toString();
    }

    public void setClipboardText(String text) {
        ClipboardManager clipboard = (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
        if (clipboard != null) {
            clipboard.setPrimaryClip(ClipData.newPlainText("Snook Legend", text));
        }
    }

    // ---------------------------------------------------------------
    // Called by the game (crates/client/src/android.rs). Each catches its
    // own exceptions: one left pending would end the process.

    public void openUrl(final String url) {
        runOnUiThread(() -> {
            try {
                startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(url)));
            } catch (Exception e) {
                Log.w(TAG, "openUrl: " + e);
            }
        });
    }

    /** A match runs for minutes without a touch (the opponent's turn), and
     * looking for an opponent too: the game keeps the screen on for them.
     * On the menus it goes dark when the phone's own timeout says, as
     * other apps do, and the game rests (see letScreenSleep). */
    public void keepScreenOn() {
        runOnUiThread(() ->
            getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON));
    }

    /** The screen goes dark again when the phone's timeout says. */
    public void letScreenSleep() {
        runOnUiThread(() ->
            getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON));
    }

    /** The share sheet with the game's invitation (Settings → Game). */
    public void share(final String text) {
        runOnUiThread(() -> {
            try {
                Intent send = new Intent(Intent.ACTION_SEND)
                    .setType("text/plain")
                    .putExtra(Intent.EXTRA_TEXT, text);
                startActivity(Intent.createChooser(send, null));
            } catch (Exception e) {
                Log.w(TAG, "share: " + e);
            }
        });
    }

    /** A new e-mail to support (Settings → Game, "Send feedback"). With no
     * mail app nothing opens: the same row copies the address. */
    public void sendMail(final String address, final String subject) {
        runOnUiThread(() -> {
            try {
                Intent mail = new Intent(Intent.ACTION_SENDTO, Uri.parse("mailto:"))
                    .putExtra(Intent.EXTRA_EMAIL, new String[] {address})
                    .putExtra(Intent.EXTRA_SUBJECT, subject);
                startActivity(mail);
            } catch (Exception e) {
                Log.w(TAG, "sendMail: " + e);
            }
        });
    }

    public void openStorePage() {
        runOnUiThread(() -> {
            String id = getPackageName();
            try {
                startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse("market://details?id=" + id)));
            } catch (ActivityNotFoundException e) {
                try {
                    startActivity(new Intent(Intent.ACTION_VIEW,
                        Uri.parse("https://play.google.com/store/apps/details?id=" + id)));
                } catch (Exception e2) {
                    Log.w(TAG, "openStorePage: " + e2);
                }
            } catch (Exception e) {
                Log.w(TAG, "openStorePage: " + e);
            }
        });
    }

    public void moveToBack() {
        runOnUiThread(() -> moveTaskToBack(true));
    }

    /** The menu's Quit: the activity ends and leaves the recent apps; its
     * end ends the game's loop and the process (vendor/miniquad). */
    public void quit() {
        runOnUiThread(this::finishAndRemoveTask);
    }

    public void askNotificationPermission() {
        if (Build.VERSION.SDK_INT < 33) {
            return;
        }
        runOnUiThread(() -> {
            try {
                if (checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS)
                        == PackageManager.PERMISSION_GRANTED) {
                    return;
                }
                SharedPreferences prefs = getSharedPreferences(PREFS, MODE_PRIVATE);
                if (prefs.getBoolean(ASKED_NOTIFICATIONS, false)) {
                    return;
                }
                prefs.edit().putBoolean(ASKED_NOTIFICATIONS, true).apply();
                requestPermissions(new String[] {Manifest.permission.POST_NOTIFICATIONS}, 1);
            } catch (Exception e) {
                Log.w(TAG, "askNotificationPermission: " + e);
            }
        });
    }

    public void notify(String title, String text) {
        try {
            if (Build.VERSION.SDK_INT >= 33
                    && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS)
                        != PackageManager.PERMISSION_GRANTED) {
                return;
            }
            NotificationManager nm = (NotificationManager) getSystemService(Context.NOTIFICATION_SERVICE);
            if (nm == null) {
                return;
            }
            if (nm.getNotificationChannel(NOTIFICATION_CHANNEL) == null) {
                // Named after the game in the system's settings.
                CharSequence name = getApplicationInfo().loadLabel(getPackageManager());
                nm.createNotificationChannel(new NotificationChannel(
                    NOTIFICATION_CHANNEL, name, NotificationManager.IMPORTANCE_HIGH));
            }
            Intent open = new Intent(this, MainActivity.class)
                .setFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_SINGLE_TOP);
            PendingIntent tap = PendingIntent.getActivity(this, 0, open,
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
            int icon = getResources().getIdentifier("ic_notification", "drawable", getPackageName());
            Notification n = new Notification.Builder(this, NOTIFICATION_CHANNEL)
                .setSmallIcon(icon != 0 ? icon : getApplicationInfo().icon)
                .setContentTitle(title)
                .setContentText(text)
                .setStyle(new Notification.BigTextStyle().bigText(text))
                .setColor(0xFF1F7A47)
                .setCategory(Notification.CATEGORY_MESSAGE)
                .setContentIntent(tap)
                .setAutoCancel(true)
                .build();
            nm.notify(NOTIFICATION_ID, n);
        } catch (Exception e) {
            Log.w(TAG, "notify: " + e);
        }
    }
}
