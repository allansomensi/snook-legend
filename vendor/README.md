# Vendored crates

`miniquad/` is miniquad 0.4.11 with twelve small fixes and two hooks, marked "Snook Legend patch" in the
source (used through `[patch.crates-io]` in the workspace `Cargo.toml`):

- `src/graphics/gl.rs`: stream buffers are re-specified ("orphaned") on every
  update. Without it, Intel graphics drivers on Windows make the 2D interface
  flicker or disappear.
- `src/graphics/gl.rs`: a pipeline can test depth without writing it
  (upstream switched the test off whenever writes were off). The haze under
  the lamps and the halos round the bulbs use it: hidden by what is solid,
  they no longer cut squares out of each other. Pipelines that test nothing
  and write nothing behave as before.
- `src/native/windows.rs`: full screen uses the monitor the window is on and
  restores the window's previous place afterwards.
- `src/native/windows.rs`: the game tells Windows it draws in the screen's
  own pixels (per monitor where Windows has it, else for the system), with
  `high_dpi` still off (its scale stays 1). Unaware of a screen scaled to
  125 % or 150 %, Windows enlarged the window's picture: blurred, and full
  screen (F11 from a window) could come out zoomed in and cut at its edges.
  The first window is as large as before on such a screen (its size times
  the monitor's scale, within its work area).
- `src/native/windows.rs`: a character beyond U+FFFF typed in two halves
  (a UTF-16 surrogate pair, as the emoji panel sends most emoji) reaches the
  game as one character; each half alone was dropped. The same for what an
  input method (IME) composes (`WM_IME_COMPOSITION`).
- `src/native/windows.rs`: the window opens on the monitor the pointer is on
  (where the game was started from), in the middle of it, not always on the
  primary monitor.
- `src/lib.rs`: the clock (`date::now`, behind macroquad's `get_time` and
  `get_frame_time`) can be held at a time and stepped by hand
  (`date::set_fixed`). Only the game's development recorder uses it
  (`crates/client/src/record.rs`): each frame of a video is exactly 1/60 s
  of the game, however long it took to draw.
- `src/event.rs` and the platforms (`src/native/linux_x11/keycodes.rs`,
  `linux_wayland.rs`, `windows.rs`, `macos.rs`, `wasm/keycodes.rs`): the
  mouse's side buttons reach the game as `MouseButton::Back` and
  `MouseButton::Forward` (X11's buttons 8 and 9, Wayland's `BTN_SIDE` and
  `BTN_EXTRA`, Windows' `WM_XBUTTONDOWN`/`WM_XBUTTONUP` with `XBUTTON1` and
  `XBUTTON2`, macOS' buttons 3 and 4, the browser's 3 and 4). Upstream
  dropped them (and took every other button on macOS for the middle one).
  The game's screens take Back as Esc (`crates/client/src/ui.rs`,
  `esc_pressed`), not at the table during a match.
- `src/graphics/gl.rs`: deleting a texture forgets it in the texture cache.
  OpenGL unbinds a texture it deletes and gives its name to the next one
  made; the cache still thought it bound, so a texture made later under the
  same name could be drawn without being bound (the bold font's atlas came
  out black after an extra flush in a frame).
- `src/native/gl.rs`: `glCopyTexSubImage2D` is loaded with the other
  OpenGL functions. The game copies each open dialog from the screen with
  it, so a dialog that closes can fade out (`crates/client/src/ui/ghost.rs`).
- `src/native/android.rs` (the Android app, see `docs/ANDROID.md`): the
  first finger down is the mouse's left button, and a second finger
  freezes the mouse where it is (the game turns macroquad's own emulation
  off, which presses the button for every finger), so a two-finger
  gesture never drags what the first finger held; `window::order_quit` ends
  the loop as on the other platforms; and when the loop ends the process
  ends with it, so the next start runs the game in a fresh process.
- `src/native/android.rs`: off the screen (home, another app, the screen
  off) the loop waits for the activity's messages instead of spinning, and
  the game still runs four times a second, drawing into a 1×1 pbuffer (or
  into no surface at all where the driver has
  `EGL_KHR_surfaceless_context`), so its connection and notifications go
  on. Upstream spun a whole core for as long as the app stayed in the
  background (warm phone, flat battery) while the game itself stood still
  until its window came back. The first waits for a window block too.
- `src/native/android.rs` and `src/native/android/ndk_utils.rs`: text goes
  to Java and comes back as UTF-16. Upstream used JNI's "modified UTF-8" as
  if it were UTF-8: pasting an emoji closed the app.
- `src/native/egl.rs` (Android, and Linux without GLX): a 24-bit depth
  buffer first (16 bits made the far walls of a 3D hall flicker through each
  other), then 16 bits, then either without multisampling, so no GPU fails
  to open the window for want of the exact format asked for.
