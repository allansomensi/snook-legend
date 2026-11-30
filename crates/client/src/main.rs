// No console window behind the game on Windows (release builds).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Snook Legend on the desktop. The game itself is the library
//! (`src/lib.rs`), which the Android build (`crates/android`) shares.

fn main() {
    snook_legend_client::run();
}
