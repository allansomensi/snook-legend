package app.snooklegend;

import android.view.KeyEvent;
import android.view.View;
import android.view.inputmethod.BaseInputConnection;

import quad_native.QuadNative;

/**
 * What the on-screen keyboard types, as characters for the game's focused
 * field. A word being composed (Chinese, Japanese, Korean, a keyboard that
 * composes anyway) is typed as it goes and corrected with backspaces
 * (U+0008) when the keyboard changes it; the game's fields take U+0008 as
 * Backspace and U+007F as Delete (crates/client/src/ui.rs).
 */
final class GameInput extends BaseInputConnection {
    private static final int BACKSPACE = 0x08;
    private static final int DELETE = 0x7f;

    /** The composing text already typed into the field. */
    private String composing = "";

    GameInput(View view) {
        super(view, false);
    }

    @Override
    public boolean commitText(CharSequence text, int newCursorPosition) {
        replaceComposing(text.toString());
        composing = "";
        return true;
    }

    @Override
    public boolean setComposingText(CharSequence text, int newCursorPosition) {
        replaceComposing(text.toString());
        composing = text.toString();
        return true;
    }

    @Override
    public boolean finishComposingText() {
        composing = "";
        return true;
    }

    @Override
    public boolean deleteSurroundingText(int beforeLength, int afterLength) {
        for (int i = 0; i < beforeLength; i++) {
            QuadNative.surfaceOnCharacter(BACKSPACE);
        }
        for (int i = 0; i < afterLength; i++) {
            QuadNative.surfaceOnCharacter(DELETE);
        }
        return true;
    }

    @Override
    public boolean performEditorAction(int actionCode) {
        enter();
        return true;
    }

    /** Types `text` in place of the composing text, from where they differ. */
    private void replaceComposing(String text) {
        int same = 0;
        while (same < composing.length() && same < text.length()
                && composing.charAt(same) == text.charAt(same)) {
            same++;
        }
        // Never split a character made of two UTF-16 units.
        if (same > 0 && Character.isHighSurrogate(composing.charAt(same - 1))) {
            same--;
        }
        int erase = composing.codePointCount(same, composing.length());
        for (int i = 0; i < erase; i++) {
            QuadNative.surfaceOnCharacter(BACKSPACE);
        }
        text.substring(same).codePoints().forEach(c -> {
            if (c == '\n') {
                enter();
            } else {
                QuadNative.surfaceOnCharacter(c);
            }
        });
    }

    private static void enter() {
        QuadNative.surfaceOnKeyDown(KeyEvent.KEYCODE_ENTER);
        QuadNative.surfaceOnKeyUp(KeyEvent.KEYCODE_ENTER);
    }
}
