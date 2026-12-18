//! Tiny persistent key=value store for settings, in each platform's own app-data folder.
//! The web build uses the browser's localStorage through the JS plugin in web/index.html.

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

#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "env")]
extern "C" {
    fn lboxes_ls_set(key: *const u8, key_len: usize, val: *const u8, val_len: usize);
    fn lboxes_ls_get(key: *const u8, key_len: usize, out: *mut u8, cap: usize) -> isize;
}
#[cfg(target_arch = "wasm32")]
const KEY: &str = "lboxes.settings";

pub fn load() -> Option<String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::fs::read_to_string(path()?).ok()
    }
    #[cfg(target_arch = "wasm32")]
    {
        let mut buf = vec![0u8; 4096];
        // SAFETY: the JS side writes at most `cap` bytes and returns how many it wrote (or < 0).
        let n = unsafe { lboxes_ls_get(KEY.as_ptr(), KEY.len(), buf.as_mut_ptr(), buf.len()) };
        if n < 0 {
            return None;
        }
        buf.truncate(n as usize);
        String::from_utf8(buf).ok()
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
    // SAFETY: pointers/lengths describe live slices; JS copies the bytes out immediately.
    unsafe {
        lboxes_ls_set(KEY.as_ptr(), KEY.len(), text.as_ptr(), text.len());
    }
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
