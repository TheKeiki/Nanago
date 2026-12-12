//! Preview of one archive entry: decide what can be shown, extract it to a
//! scratch folder (on a worker thread) and read it back as text or an image.

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use gtk::glib;
use septima_engine::{ArchiveEntry, CancelToken, ExtractRequest};

/// Text shown from a file, at most this many bytes.
pub const TEXT_MAX_BYTES: u64 = 1024 * 1024;
/// Known text types are extracted up to this size to read their first MB.
const TEXT_EXTRACT_CAP: u64 = 64 * 1024 * 1024;
/// Unknown types are sniffed (text or binary?) only when small.
const SNIFF_EXTRACT_CAP: u64 = 8 * 1024 * 1024;
const IMAGE_EXTRACT_CAP: u64 = 20 * 1024 * 1024;

const TEXT_EXTS: &[&str] = &[
    "txt", "md", "markdown", "ini", "cfg", "conf", "log", "json", "xml", "yaml", "yml", "toml", "csv", "tsv",
    "html", "htm", "css", "js", "ts", "rs", "py", "sh", "c", "h", "cpp", "hpp", "java", "php", "sql", "nfo",
    "diff", "patch", "properties", "bat", "cmd", "srt", "ass", "vtt", "lrc", "inf", "rc", "desktop", "lua",
];
const IMAGE_EXTS: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "bmp", "svg"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A known text type.
    Text,
    /// Unknown type, small enough to look inside.
    Sniff,
    Image,
    /// Not worth extracting: show the info card only.
    None,
}

pub enum Data {
    Text { text: String, truncated: bool },
    Image(PathBuf),
    /// Extracted fine but isn't something we can show.
    NoPreview,
    Failed(String),
}

pub fn classify(entry: &ArchiveEntry) -> Kind {
    if entry.is_dir {
        return Kind::None;
    }
    let ext = entry
        .path
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    if IMAGE_EXTS.contains(&ext.as_str()) {
        return if entry.size <= IMAGE_EXTRACT_CAP { Kind::Image } else { Kind::None };
    }
    if TEXT_EXTS.contains(&ext.as_str()) {
        return if entry.size <= TEXT_EXTRACT_CAP { Kind::Text } else { Kind::None };
    }
    if entry.size <= SNIFF_EXTRACT_CAP {
        Kind::Sniff
    } else {
        Kind::None
    }
}

/// Where preview files are staged.
pub fn base_dir() -> PathBuf {
    glib::user_cache_dir().join("septima-preview")
}

/// Extract `entry` into `dir` and read it back. Blocking: run on a worker.
pub fn load(
    archive: &Path,
    password: Option<String>,
    entry: &ArchiveEntry,
    kind: Kind,
    dir: &Path,
    cancel: &CancelToken,
    text_charset: Option<&str>,
) -> Data {
    if let Err(err) = std::fs::create_dir_all(dir) {
        return Data::Failed(err.to_string());
    }
    let mut req = ExtractRequest::new(archive, dir);
    req.password = password;
    req.entries = vec![entry.path.clone()];
    if let Err(err) = septima_engine::run_extract(&septima_engine::sevenzip_path(), &req, cancel, |_| {}) {
        return Data::Failed(err.to_string());
    }
    let file = dir.join(septima_engine::key_to_os(&entry.path));
    if !file.is_file() {
        return Data::NoPreview;
    }
    match kind {
        Kind::Image => Data::Image(file),
        Kind::Text => read_text(&file, true, text_charset),
        _ => read_text(&file, false, text_charset),
    }
}

fn read_text(file: &Path, known_text: bool, charset: Option<&str>) -> Data {
    let mut buf = Vec::new();
    let read = File::open(file).and_then(|f| f.take(TEXT_MAX_BYTES + 8).read_to_end(&mut buf));
    if let Err(err) = read {
        return Data::Failed(err.to_string());
    }
    let truncated = buf.len() as u64 > TEXT_MAX_BYTES;
    buf.truncate(TEXT_MAX_BYTES as usize);
    let utf16 = buf.starts_with(&[0xFF, 0xFE]) || buf.starts_with(&[0xFE, 0xFF]);
    if !utf16 && buf[..buf.len().min(8192)].contains(&0) {
        return Data::NoPreview;
    }
    match decode_text(&buf, utf16, charset) {
        Some(text) => Data::Text { text, truncated },
        None if known_text => Data::Text { text: String::from_utf8_lossy(&buf).into_owned(), truncated },
        None => Data::NoPreview,
    }
}

/// UTF-8 (or UTF-16 with a BOM) first, then the legacy encodings, as MacZip
/// guesses: Shift-JIS (CP932), then Windows-1252. The charset menu will let
/// the user override this.
fn decode_text(buf: &[u8], utf16: bool, charset: Option<&str>) -> Option<String> {
    if utf16 {
        return convert_to_utf8(buf, "UTF-16");
    }
    let buf = buf.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(buf);
    // A charset picked in the menu wins; if it can't read the file, guess.
    if let Some(text) = charset.and_then(|cs| convert_to_utf8(buf, cs)) {
        return Some(text);
    }
    match std::str::from_utf8(buf) {
        Ok(s) => return Some(s.to_owned()),
        // The 1 MB cut can land inside a character: keep what is whole.
        Err(e) if e.error_len().is_none() => {
            return Some(String::from_utf8_lossy(&buf[..e.valid_up_to()]).into_owned())
        }
        Err(_) => {}
    }
    ["CP932", "CP1252"].iter().find_map(|cs| convert_to_utf8(buf, cs))
}

fn convert_to_utf8(buf: &[u8], from: &str) -> Option<String> {
    let (out, _) = glib::convert(buf, "UTF-8", from).ok()?;
    String::from_utf8(out.to_vec()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str, size: u64) -> ArchiveEntry {
        ArchiveEntry { path: path.into(), size, ..Default::default() }
    }

    #[test]
    fn classifies_by_extension_and_size() {
        assert_eq!(classify(&file("a/b.PNG", 10)), Kind::Image);
        assert_eq!(classify(&file("a/b.png", 30 << 20)), Kind::None);
        assert_eq!(classify(&file("setup.ini", 10)), Kind::Text);
        assert_eq!(classify(&file("README", 10)), Kind::Sniff);
        assert_eq!(classify(&file("big.bin", 9 << 20)), Kind::None);
    }
}
