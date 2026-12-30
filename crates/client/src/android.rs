//! The Android app around the game (`android/` in the repository).
//!
//! What the game asks of the app's activity through JNI (open a link, the
//! game's page on Google Play, step back to the home screen, close the game,
//! show a notification), and what the activity tells the game: `crates/android`
//! receives its calls and forwards them here.
//!
//! The activity's methods catch their own exceptions; a call never leaves
//! one pending (it would end the process at the next JNI call).

use std::ffi::CString;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use macroquad::miniquad::native::android::{ACTIVITY, attach_jni_env, ndk_sys};

static KEYBOARD: AtomicBool = AtomicBool::new(false);
static KEYBOARD_HEIGHT: AtomicU32 = AtomicU32::new(0);
static FOREGROUND: AtomicBool = AtomicBool::new(true);

/// The activity: the on-screen keyboard came up (`true`), covering `height`
/// pixels of the game from the bottom, or went away.
pub fn keyboard_shown(shown: bool, height: u32) {
    KEYBOARD.store(shown, Ordering::Relaxed);
    KEYBOARD_HEIGHT.store(if shown { height } else { 0 }, Ordering::Relaxed);
}

/// How many pixels of the game the on-screen keyboard covers (0 when away).
pub(crate) fn keyboard_height() -> u32 {
    KEYBOARD_HEIGHT.load(Ordering::Relaxed)
}

/// The on-screen keyboard is up (as the activity last said).
pub(crate) fn keyboard_visible() -> bool {
    KEYBOARD.load(Ordering::Relaxed)
}

/// The activity: the game is on the screen (`true`) or in the background.
pub fn foreground(on: bool) {
    FOREGROUND.store(on, Ordering::Relaxed);
}

/// The game is on the screen.
pub(crate) fn in_foreground() -> bool {
    FOREGROUND.load(Ordering::Relaxed)
}

/// Opens `url` in the browser (or the app that takes it).
pub(crate) fn open_url(url: &str) {
    call_with_strings("openUrl", &[url]);
}

/// Opens the game's page on Google Play (to update it).
pub(crate) fn open_store_page() {
    call_with_strings("openStorePage", &[]);
}

/// The phone's share sheet with `text` (an app to send it with).
pub(crate) fn share(text: &str) {
    call_with_strings("share", &[text]);
}

/// A new e-mail to `address` about `subject` in the phone's mail app.
pub(crate) fn send_mail(address: &str, subject: &str) {
    call_with_strings("sendMail", &[address, subject]);
}

/// Keeps the screen on (`on`: a match, looking for an opponent) or lets it
/// go dark when the phone's timeout says (the menus).
pub(crate) fn keep_screen_on(on: bool) {
    call_with_strings(if on { "keepScreenOn" } else { "letScreenSleep" }, &[]);
}

/// Steps back to the home screen, the game kept as it is (Back on the main
/// menu, as other apps do).
pub(crate) fn move_to_back() {
    call_with_strings("moveToBack", &[]);
}

/// Closes the game (the menu's Quit): the activity ends and leaves the
/// recent apps, which ends the game's loop and its process.
pub(crate) fn quit() {
    call_with_strings("quit", &[]);
}

/// A notification (the game is in the background): an invitation, the
/// opponent's move in a daily game…
pub(crate) fn notify(title: &str, text: &str) {
    call_with_strings("notify", &[title, text]);
}

/// The reminders to show with the game closed, in place of the ones waiting:
/// a line each (Unix time, a tab, the text). `channel`: what the phone's
/// settings call them.
pub(crate) fn set_reminders(list: &str, channel: &str) {
    call_with_strings("setReminders", &[list, channel]);
}

/// Google Play's card to rate the game (Google decides whether it shows).
pub(crate) fn ask_review() {
    call_with_strings("askReview", &[]);
}

/// Asks, once, for permission to show notifications (Android 13 and later
/// ask the player; the activity does nothing when it was asked already).
pub(crate) fn ask_notification_permission() {
    call_with_strings("askNotificationPermission", &[]);
}

/// Calls `void method(String…)` on the activity with up to two strings.
fn call_with_strings(method: &str, args: &[&str]) {
    let Ok(strings) = args.iter().map(|s| CString::new(*s)).collect::<Result<Vec<_>, _>>() else {
        return;
    };
    // SAFETY: `ACTIVITY` is the global reference miniquad made to the
    // activity before the game started, never released while it runs;
    // `attach_jni_env` gives this thread's JNI environment (attaching it
    // when needed). Each local reference made here is deleted before
    // returning, and a pending exception is cleared.
    unsafe {
        let activity = ACTIVITY;
        if activity.is_null() {
            return;
        }
        let env = attach_jni_env();
        let new_string = (**env).NewStringUTF.unwrap();
        let jstrings: Vec<ndk_sys::jobject> =
            strings.iter().map(|s| new_string(env, s.as_ptr())).collect();
        match jstrings.as_slice() {
            [] => macroquad::miniquad::call_void_method!(env, activity, method, "()V"),
            [a] => macroquad::miniquad::call_void_method!(
                env,
                activity,
                method,
                "(Ljava/lang/String;)V",
                *a
            ),
            [a, b] => macroquad::miniquad::call_void_method!(
                env,
                activity,
                method,
                "(Ljava/lang/String;Ljava/lang/String;)V",
                *a,
                *b
            ),
            _ => {}
        }
        if (**env).ExceptionCheck.unwrap()(env) != 0 {
            (**env).ExceptionClear.unwrap()(env);
        }
        for s in jstrings {
            (**env).DeleteLocalRef.unwrap()(env, s);
        }
    }
}
