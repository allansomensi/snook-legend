//! Snook Legend on Android: the library the app's activity loads
//! (`android/java/app/snooklegend/MainActivity.java`, packed by
//! `tools/android.py`).
//!
//! The game is the same as on the desktop (`snook_legend_client::run`);
//! this crate only gives Java the names it calls: miniquad's own start
//! (`quad_main`, called once the activity exists) and what the activity
//! tells the game about the phone. The rest of the conversation with the
//! activity lives in the client (`crates/client/src/android.rs`).
#![cfg(target_os = "android")]

use std::ffi::c_void;

/// miniquad's Java side calls this once the activity is created.
#[unsafe(no_mangle)]
pub extern "C" fn quad_main() {
    snook_legend_client::run();
}

/// `MainActivity.nativeKeyboardShown(boolean, int)`: the on-screen keyboard
/// came up, covering `height` pixels of the game from the bottom, or went
/// away (the player can hide it at any time).
#[unsafe(no_mangle)]
pub extern "system" fn Java_app_snooklegend_MainActivity_nativeKeyboardShown(
    _env: *mut c_void,
    _class: *mut c_void,
    shown: u8,
    height: i32,
) {
    snook_legend_client::android::keyboard_shown(shown != 0, height.max(0) as u32);
}

/// `MainActivity.nativeForeground(boolean)`: the game is on the screen, or
/// went to the background (home, another app, the screen turned off).
#[unsafe(no_mangle)]
pub extern "system" fn Java_app_snooklegend_MainActivity_nativeForeground(
    _env: *mut c_void,
    _class: *mut c_void,
    foreground: u8,
) {
    snook_legend_client::android::foreground(foreground != 0);
}
