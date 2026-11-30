package app.snooklegend;

import android.graphics.Color;
import android.graphics.Insets;
import android.graphics.Rect;
import android.os.Build;
import android.view.DisplayCutout;
import android.view.View;
import android.view.WindowInsets;
import android.widget.FrameLayout;

/**
 * Holds the game's surface clear of the camera cutout and the system bars
 * (when they show); the margins are black. The on-screen keyboard covers
 * the bottom of the game instead: the game is told how much of it, and
 * slides its interface up so the field being typed in stays in sight
 * (crates/client/src/ui.rs).
 */
final class SafeAreaLayout extends FrameLayout implements View.OnApplyWindowInsetsListener {
    private final MainActivity activity;
    private final Rect visible = new Rect();

    SafeAreaLayout(MainActivity activity) {
        super(activity);
        this.activity = activity;
        setBackgroundColor(Color.BLACK);
        setOnApplyWindowInsetsListener(this);
        if (Build.VERSION.SDK_INT < 30) {
            // No keyboard insets before Android 11: measure what it leaves visible.
            getViewTreeObserver().addOnGlobalLayoutListener(this::measureKeyboard);
        }
    }

    @Override
    public WindowInsets onApplyWindowInsets(View v, WindowInsets insets) {
        if (Build.VERSION.SDK_INT >= 30) {
            Insets safe = insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
            Insets ime = insets.getInsets(WindowInsets.Type.ime());
            v.setPadding(safe.left, safe.top, safe.right, safe.bottom);
            boolean shown = insets.isVisible(WindowInsets.Type.ime());
            // How much of the surface (above the bottom margin) it covers.
            activity.keyboardShown(shown, shown ? Math.max(0, ime.bottom - safe.bottom) : 0);
            return WindowInsets.CONSUMED;
        }
        if (Build.VERSION.SDK_INT >= 28) {
            DisplayCutout cutout = insets.getDisplayCutout();
            if (cutout != null) {
                setPadding(cutout.getSafeInsetLeft(), cutout.getSafeInsetTop(),
                    cutout.getSafeInsetRight(), getPaddingBottom());
            }
        }
        return insets;
    }

    private void measureKeyboard() {
        View root = getRootView();
        root.getWindowVisibleDisplayFrame(visible);
        int covered = Math.max(0, root.getHeight() - visible.bottom);
        boolean shown = covered > root.getHeight() * 0.15;
        activity.keyboardShown(shown, shown ? covered : 0);
    }
}
