//! Small helpers that talk to the operating system.

/// Writes `data` beside `path` and moves it over, flushed to the disk first:
/// neither a crash nor a power cut leaves half a file (or an empty one) in
/// place of the last good one.
pub fn write_atomically(path: &std::path::Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let tmp = path.with_extension("tmp");
    let mut file = std::fs::File::create(&tmp)?;
    file.write_all(data)?;
    file.sync_all()?;
    drop(file);
    std::fs::rename(&tmp, path)
}

/// Opens `url` in the default browser. Only `https://` addresses are opened
/// (they come from the server: never run anything else).
pub fn open_url(url: &str) -> bool {
    let unsafe_char = |c: char| c.is_whitespace() || c.is_control() || c == '"' || c == '\\';
    if !url.starts_with("https://") || url.chars().any(unsafe_char) {
        return false;
    }
    open_default(url)
}

/// The Microsoft Store's "Downloads and updates" page.
pub fn open_store_updates() -> bool {
    open_default("ms-windows-store://downloadsandupdates")
}

/// The game's page on Google Play (the Android app's updates).
pub fn open_store_page() {
    #[cfg(target_os = "android")]
    crate::android::open_store_page();
}

/// The Microsoft Store's page for rating the game (`ms-windows-store://review/…`).
pub fn open_store_review(url: &str) -> bool {
    url.starts_with("ms-windows-store://review/") && open_default(url)
}

/// A new e-mail to `address` about `subject` in the system's mail program
/// (a computer may have none: the caller also offers to copy the address).
#[cfg_attr(target_os = "android", allow(dead_code))]
pub fn open_mail(address: &str, subject: &str) -> bool {
    open_default(&mailto(address, subject))
}

/// `mailto:` with the subject percent-encoded (only letters, digits and
/// `-._~` are left as they are).
#[cfg_attr(target_os = "android", allow(dead_code))]
fn mailto(address: &str, subject: &str) -> String {
    let mut url = format!("mailto:{address}?subject=");
    for b in subject.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            url.push(b as char);
        } else {
            url.push_str(&format!("%{b:02X}"));
        }
    }
    url
}

/// The language and country the system (or, on Android, this app) is set
/// to, as a tag like "pt-BR".
pub fn system_locale() -> Option<String> {
    // The activity passes the app's own language (Android 13 lets each app
    // have one), which the system's properties don't know.
    if cfg!(target_os = "android")
        && let Some(tag) = std::env::var("SNOOK_LEGEND_LOCALE").ok().filter(|t| !t.is_empty())
    {
        return Some(tag);
    }
    sys_locale::get_locale()
}

/// Windows: ShellExecuteW, which hands the whole address to the browser
/// without a shell. `explorer <url>` drops everything after `#`, and
/// Stripe's checkout pages need that part ("This link is incomplete").
#[cfg(windows)]
fn open_default(url: &str) -> bool {
    use std::ffi::{OsStr, c_void};
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ShellExecuteW(
            hwnd: *mut c_void,
            operation: *const u16,
            file: *const u16,
            parameters: *const u16,
            directory: *const u16,
            show: i32,
        ) -> *mut c_void;
    }
    let wide = |s: &str| OsStr::new(s).encode_wide().chain(Some(0)).collect::<Vec<u16>>();
    let (operation, file) = (wide("open"), wide(url));
    const SW_SHOWNORMAL: i32 = 1;
    // SAFETY: both strings are NUL-terminated UTF-16 that outlive the call;
    // the other pointers may be null.
    let r = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            operation.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    // Values above 32 mean success.
    r as isize > 32
}

/// Android: the activity opens it (an Intent).
#[cfg(target_os = "android")]
fn open_default(url: &str) -> bool {
    crate::android::open_url(url);
    true
}

#[cfg(not(any(windows, target_os = "android")))]
fn open_default(url: &str) -> bool {
    use std::process::Command;
    let program = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    Command::new(program).arg(url).spawn().is_ok()
}

/// Now, in Unix seconds.
pub fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_https_is_opened() {
        assert!(!super::open_url("file:///etc/passwd"));
        assert!(!super::open_url("calc.exe"));
        assert!(!super::open_url("https://x.example/a b"));
        assert!(!super::open_store_review("https://x.example/"));
    }

    #[test]
    fn the_subject_of_an_email_is_encoded() {
        assert_eq!(
            super::mailto("support@snooklegend.app", "Snook Legend 0.14.8 (Android)"),
            "mailto:support@snooklegend.app?subject=Snook%20Legend%200.14.8%20%28Android%29"
        );
        assert_eq!(super::mailto("a@b.c", "&x=é"), "mailto:a@b.c?subject=%26x%3D%C3%A9");
    }
}
