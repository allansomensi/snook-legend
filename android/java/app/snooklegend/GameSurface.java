package app.snooklegend;

import android.content.Context;
import android.os.Build;
import android.text.InputType;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.view.View;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;

import quad_native.QuadNative;

/** The game's surface: the GL output, the fingers and the keys, for miniquad. */
final class GameSurface extends SurfaceView
        implements View.OnTouchListener, View.OnKeyListener, SurfaceHolder.Callback {

    GameSurface(Context context) {
        super(context);
        getHolder().addCallback(this);
        setFocusable(true);
        setFocusableInTouchMode(true);
        requestFocus();
        setOnTouchListener(this);
        setOnKeyListener(this);
    }

    @Override
    public void surfaceCreated(SurfaceHolder holder) {
        Surface surface = holder.getSurface();
        if (Build.VERSION.SDK_INT >= 30) {
            // The game draws 60 frames a second: a 90 or 120 Hz screen may
            // run at 60 for it, which saves the battery.
            try {
                surface.setFrameRate(60f, Surface.FRAME_RATE_COMPATIBILITY_DEFAULT);
            } catch (Exception e) {
                // Only a hint.
            }
        }
        QuadNative.surfaceOnSurfaceCreated(surface);
    }

    @Override
    public void surfaceDestroyed(SurfaceHolder holder) {
        QuadNative.surfaceOnSurfaceDestroyed(holder.getSurface());
    }

    @Override
    public void surfaceChanged(SurfaceHolder holder, int format, int width, int height) {
        QuadNative.surfaceOnSurfaceChanged(holder.getSurface(), width, height);
    }

    /** Phases as miniquad numbers them: moved, ended, started, cancelled. */
    private static final int MOVED = 0, ENDED = 1, STARTED = 2, CANCELLED = 3;

    @Override
    public boolean onTouch(View v, MotionEvent event) {
        switch (event.getActionMasked()) {
            case MotionEvent.ACTION_MOVE:
                for (int i = 0; i < event.getPointerCount(); i++) {
                    QuadNative.surfaceOnTouch(event.getPointerId(i), MOVED, event.getX(i), event.getY(i));
                }
                break;
            case MotionEvent.ACTION_DOWN:
            case MotionEvent.ACTION_POINTER_DOWN: {
                int i = event.getActionIndex();
                QuadNative.surfaceOnTouch(event.getPointerId(i), STARTED, event.getX(i), event.getY(i));
                break;
            }
            case MotionEvent.ACTION_UP:
            case MotionEvent.ACTION_POINTER_UP: {
                int i = event.getActionIndex();
                QuadNative.surfaceOnTouch(event.getPointerId(i), ENDED, event.getX(i), event.getY(i));
                break;
            }
            case MotionEvent.ACTION_CANCEL:
                for (int i = 0; i < event.getPointerCount(); i++) {
                    QuadNative.surfaceOnTouch(event.getPointerId(i), CANCELLED, event.getX(i), event.getY(i));
                }
                break;
            default:
                break;
        }
        return true;
    }

    @Override
    @SuppressWarnings("deprecation")
    public boolean onKey(View v, int keyCode, KeyEvent event) {
        switch (keyCode) {
            // The system's: the volume, and Back (MainActivity sends it on).
            case KeyEvent.KEYCODE_VOLUME_UP:
            case KeyEvent.KEYCODE_VOLUME_DOWN:
            case KeyEvent.KEYCODE_VOLUME_MUTE:
            case KeyEvent.KEYCODE_BACK:
                return false;
            default:
                break;
        }
        if (keyCode != 0) {
            if (event.getAction() == KeyEvent.ACTION_DOWN) {
                QuadNative.surfaceOnKeyDown(keyCode);
            } else if (event.getAction() == KeyEvent.ACTION_UP) {
                QuadNative.surfaceOnKeyUp(keyCode);
            }
        }
        // A key's letter (a hardware keyboard, or a key the on-screen one
        // sent as a key): on its release, as miniquad expects.
        if (event.getAction() == KeyEvent.ACTION_UP || event.getAction() == KeyEvent.ACTION_MULTIPLE) {
            int character = event.getUnicodeChar();
            if (character == 0 && event.getCharacters() != null && !event.getCharacters().isEmpty()) {
                event.getCharacters().codePoints().forEach(QuadNative::surfaceOnCharacter);
            } else if (character != 0 && character != '\n' && character != '\t') {
                QuadNative.surfaceOnCharacter(character);
            }
        }
        return true;
    }

    @Override
    public boolean onCheckIsTextEditor() {
        return true;
    }

    @Override
    public InputConnection onCreateInputConnection(EditorInfo outAttrs) {
        // Plain text with every letter, accent and emoji, without the
        // keyboard's suggestions (the game's fields can't show them).
        outAttrs.inputType = InputType.TYPE_CLASS_TEXT
            | InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD
            | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS;
        outAttrs.imeOptions = EditorInfo.IME_FLAG_NO_FULLSCREEN
            | EditorInfo.IME_FLAG_NO_EXTRACT_UI
            | EditorInfo.IME_ACTION_DONE;
        return new GameInput(this);
    }
}
