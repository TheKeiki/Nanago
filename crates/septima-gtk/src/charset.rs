//! Names of entries in legacy-encoded archives.
//!
//! The engine keeps every entry path as raw bytes (see `septima_engine::keys`).
//! This module turns those bytes into readable text with a charset the user
//! picked — or one guessed from the names — and can give extracted files the
//! readable names on disk.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use gtk::glib;

/// One entry of the charset menu. `code` is the iconv name; empty for Auto.
pub struct Choice {
    pub id: &'static str,
    pub label: &'static str,
    pub code: &'static str,
}

/// Menu order. Keep in sync with `charset_menu` in archive_view.blp.
pub const CHOICES: &[Choice] = &[
    Choice { id: "auto", label: "Autodetect Charset", code: "" },
    Choice { id: "utf8", label: "Unicode (UTF-8)", code: "UTF-8" },
    Choice { id: "sjis", label: "Japanese (Shift-JIS)", code: "CP932" },
    Choice { id: "eucjp", label: "Japanese (EUC-JP)", code: "EUC-JP" },
    Choice { id: "gbk", label: "Chinese Simplified (GBK)", code: "GB18030" },
    Choice { id: "big5", label: "Chinese Traditional (Big5)", code: "BIG5" },
    Choice { id: "korean", label: "Korean (CP949)", code: "CP949" },
    Choice { id: "cp1251", label: "Cyrillic (Windows-1251)", code: "CP1251" },
    Choice { id: "cp866", label: "Cyrillic (DOS, CP866)", code: "CP866" },
    Choice { id: "koi8r", label: "Cyrillic (KOI8-R)", code: "KOI8-R" },
    Choice { id: "cp1250", label: "Central European (Windows-1250)", code: "CP1250" },
    Choice { id: "cp1253", label: "Greek (Windows-1253)", code: "CP1253" },
    Choice { id: "cp1254", label: "Turkish (Windows-1254)", code: "CP1254" },
    Choice { id: "cp1255", label: "Hebrew (Windows-1255)", code: "CP1255" },
    Choice { id: "cp1256", label: "Arabic (Windows-1256)", code: "CP1256" },
    Choice { id: "cp1257", label: "Baltic (Windows-1257)", code: "CP1257" },
    Choice { id: "cp874", label: "Thai (Windows-874)", code: "CP874" },
    Choice { id: "cp1258", label: "Vietnamese (Windows-1258)", code: "CP1258" },
    Choice { id: "cp1252", label: "Western (Windows-1252)", code: "CP1252" },
    Choice { id: "cp437", label: "Western (DOS, CP437)", code: "CP437" },
];

pub fn choice(id: &str) -> &'static Choice {
    CHOICES.iter().find(|c| c.id == id).unwrap_or(&CHOICES[0])
}

/// Readable label for an iconv code (the menu's, or the code itself).
pub fn label_for_code(code: &str) -> String {
    CHOICES.iter().find(|c| c.code == code).map(|c| c.label.to_string()).unwrap_or_else(|| code.to_string())
}

/// `bytes` converted from `code` to UTF-8, or `None` when they aren't valid in it.
pub fn convert_strict(bytes: &[u8], code: &str) -> Option<String> {
    if code == "UTF-8" {
        return String::from_utf8(bytes.to_vec()).ok();
    }
    let (out, _) = glib::convert(bytes, "UTF-8", code).ok()?;
    String::from_utf8(out.to_vec()).ok()
}

/// Readable text for `bytes`; whatever doesn't fit `code` shows as U+FFFD.
pub fn decode_bytes(bytes: &[u8], code: &str) -> String {
    if bytes.is_ascii() {
        return String::from_utf8_lossy(bytes).into_owned();
    }
    convert_strict(bytes, code).unwrap_or_else(|| String::from_utf8_lossy(bytes).into_owned())
}

/// Readable text for an engine path key.
pub fn decode_key(key: &str, code: &str) -> String {
    decode_bytes(&septima_engine::key_to_bytes(key), code)
}

/// Guess the charset of a whole archive from its names, as MacZip does: UTF-8
/// if every name is valid UTF-8, else Shift-JIS, else Windows-1252, else
/// Latin-1 (which accepts anything).
pub fn detect<'a>(keys: impl Iterator<Item = &'a str>) -> &'static str {
    let raws: Vec<Vec<u8>> = keys
        .map(septima_engine::key_to_bytes)
        .filter(|b| !b.is_ascii())
        .collect();
    if raws.iter().all(|b| std::str::from_utf8(b).is_ok()) {
        return "UTF-8";
    }
    for code in ["CP932", "CP1252"] {
        if raws.iter().all(|b| convert_strict(b, code).is_some()) {
            return code;
        }
    }
    "ISO-8859-1"
}

fn components(key: &str) -> Vec<Vec<u8>> {
    septima_engine::key_to_bytes(key)
        .split(|b| *b == b'/')
        .filter(|c| !c.is_empty())
        .map(<[u8]>::to_vec)
        .collect()
}

/// `key` as a relative path of readable components.
pub fn decoded_rel_path(key: &str, code: &str) -> PathBuf {
    components(key).iter().map(|c| decode_bytes(c, code)).collect()
}

/// After extracting into `dest`, rename what `7zz` wrote under raw-byte names
/// to their readable names, so file managers can show them. Existing files
/// are never replaced; a name that can't be renamed stays as it was.
pub fn fix_names(dest: &Path, keys: &[String], code: &str) {
    use std::os::unix::ffi::OsStrExt;

    let mut prefixes: BTreeSet<(usize, Vec<Vec<u8>>)> = BTreeSet::new();
    for key in keys {
        let comps = components(key);
        for n in 1..=comps.len() {
            prefixes.insert((n, comps[..n].to_vec()));
        }
    }
    for (n, comps) in prefixes {
        let mut parent = dest.to_path_buf();
        for comp in &comps[..n - 1] {
            parent.push(decode_bytes(comp, code));
        }
        let raw = &comps[n - 1];
        let readable = decode_bytes(raw, code);
        if readable.as_bytes() == raw.as_slice() {
            continue;
        }
        let from = parent.join(std::ffi::OsStr::from_bytes(raw));
        let to = parent.join(&readable);
        if from.symlink_metadata().is_ok() && to.symlink_metadata().is_err() {
            let _ = std::fs::rename(&from, &to);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SJIS_NIHONGO: &[u8] = b"\x93\xfa\x96{\x8c\xea.txt";

    fn key(bytes: &[u8]) -> String {
        septima_engine::key_from_bytes(bytes)
    }

    #[test]
    fn decodes_shift_jis() {
        assert_eq!(decode_key(&key(SJIS_NIHONGO), "CP932"), "日本語.txt");
    }

    #[test]
    fn detects_utf8_then_shift_jis() {
        let utf8 = key("日本語.txt".as_bytes());
        assert_eq!(detect([utf8.as_str(), "plain.txt"].into_iter()), "UTF-8");
        let sjis = key(SJIS_NIHONGO);
        assert_eq!(detect([sjis.as_str()].into_iter()), "CP932");
        assert_eq!(detect(["only-ascii.txt"].into_iter()), "UTF-8");
    }

    #[test]
    fn extracted_files_get_readable_names() {
        let dir = std::env::temp_dir().join(format!("nanago-fixnames-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let raw_dir = key(b"\x83e\x83N\x83X\x83`\x83\x83");
        let sub = format!("{raw_dir}/{}", key(SJIS_NIHONGO));
        {
            use std::os::unix::ffi::OsStrExt;
            let d = dir.join(std::ffi::OsStr::from_bytes(b"\x83e\x83N\x83X\x83`\x83\x83"));
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join(std::ffi::OsStr::from_bytes(SJIS_NIHONGO)), b"x").unwrap();
        }
        fix_names(&dir, &[sub.clone()], "CP932");
        assert!(dir.join("テクスチャ/日本語.txt").is_file());
        assert_eq!(decoded_rel_path(&sub, "CP932"), PathBuf::from("テクスチャ/日本語.txt"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
