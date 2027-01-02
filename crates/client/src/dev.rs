//! Development switches read from the environment (automated matches,
//! screenshots). Release builds ignore them all: one of them lets the
//! computer play a seat online, which must never reach players.

/// The variable's value in development builds; always `None` in release.
pub fn var(name: &str) -> Option<String> {
    if cfg!(debug_assertions) { std::env::var(name).ok() } else { None }
}

/// Whether the variable is set (development builds only).
pub fn flag(name: &str) -> bool {
    var(name).is_some()
}

/// A shader's text: the built-in one, or, with `SNOOK_LEGEND_SHADERS` naming
/// a folder of sources, that of the constant `name` in its file `file` as it
/// is now (a shader is tried without building the game again).
pub fn shader(file: &str, name: &str, built_in: &str) -> String {
    var("SNOOK_LEGEND_SHADERS")
        .and_then(|dir| std::fs::read_to_string(std::path::Path::new(&dir).join(file)).ok())
        .and_then(|text| {
            let from = text.split_once(&format!("const {name}: &str = r#\""))?.1;
            Some(from.split_once("\"#;")?.0.to_string())
        })
        .unwrap_or_else(|| built_in.to_string())
}
