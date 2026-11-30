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
 * Holds the game's surface clear of the camera cutout, the system bars
 * (when they show) and the on-screen keyboard: the surface shrinks to what
 * is left, so nothing of the game is ever under them. The margins are black.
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
            // No keyboard insets before Android 11 (and a full-screen window
            // isn't resized for the keyboard): measure what it leaves visible.
            getViewTreeObserver().addOnGlobalLayoutListener(this::measureKeyboard);
        }
    }

    @Override
    public WindowInsets onApplyWindowInsets(View v, WindowInsets insets) {
        if (Build.VERSION.SDK_INT >= 30) {
            Insets safe = insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
            Insets ime = insets.getInsets(WindowInsets.Type.ime());
            v.setPadding(safe.left, safe.top, safe.right, Math.max(safe.bottom, ime.bottom));
            activity.keyboardShown(insets.isVisible(WindowInsets.Type.ime()));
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
        int bottom = shown ? covered : 0;
        if (getPaddingBottom() != bottom) {
            setPadding(getPaddingLeft(), getPaddingTop(), getPaddingRight(), bottom);
        }
        activity.keyboardShown(shown);
    }
}
