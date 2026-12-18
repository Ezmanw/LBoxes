//! Tiny persistent key=value store for settings, in each platform's own app-data folder.
//! (The web build has no filesystem, so it simply does not persist.)

#[cfg(not(target_arch = "wasm32"))]
fn path() -> Option<std::path::PathBuf> {
    use std::path::PathBuf;
    // an empty value counts as unset (the XDG spec says so, and it avoids writing into the working directory)
    let env = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let dir = if cfg!(target_os = "android") {
        // the app's private data directory (always writable by the app itself)
        Some(PathBuf::from("/data/data/app.dotsandboxes.lboxes/files"))
    } else if cfg!(target_os = "windows") {
        env("APPDATA").map(|p| p.join("lboxes"))
    } else if cfg!(any(target_os = "macos", target_os = "ios")) {
        env("HOME").map(|p| p.join("Library").join("Application Support").join("lboxes"))
    } else {
        env("XDG_CONFIG_HOME").or_else(|| env("HOME").map(|h| h.join(".config"))).map(|p| p.join("lboxes"))
    }?;
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir.join("settings.txt"))
}

pub fn load() -> Option<String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::fs::read_to_string(path()?).ok()
    }
    #[cfg(target_arch = "wasm32")]
    {
        None
    }
}

pub fn save(text: &str) {
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(p) = path() {
        // write to a temp file and rename so a crash can never leave half a file behind
        let tmp = p.with_extension("tmp");
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(&tmp, &p);
        }
    }
    #[cfg(target_arch = "wasm32")]
    let _ = text;
}

/// Parse `key=value` lines.
pub fn parse(text: &str) -> std::collections::HashMap<String, String> {
    text.lines()
        .filter_map(|l| {
            let (k, v) = l.split_once('=')?;
            Some((k.trim().to_string(), v.trim().to_string()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_pairs_and_ignores_junk() {
        let m = parse("a=1\n  b = two \nnot a pair\n=x\nc=");
        assert_eq!(m.get("a").map(String::as_str), Some("1"));
        assert_eq!(m.get("b").map(String::as_str), Some("two"));
        assert_eq!(m.get("c").map(String::as_str), Some(""));
        assert!(!m.contains_key("not a pair"));
    }
}
