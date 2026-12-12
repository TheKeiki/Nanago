//! Entry paths as raw bytes.
//!
//! `7zz` prints a ZIP's legacy-encoded names (Shift-JIS, GBK, CP437, ...) as
//! they are stored, and wants the same bytes back to find an entry. Neither
//! the engine nor `7zz` knows the encoding, so the engine keeps each path as a
//! *key*: a `String` with one char per raw byte, lossless in both directions.
//! ASCII stays itself; a byte >= 0x80 becomes a private-use char (which, unlike
//! U+0085 or U+00A0, no `trim()` will eat). The UI turns keys into readable
//! names with whichever charset the user picks; everything handed back to
//! `7zz` (extract, delete, rename, test) goes through [`key_to_os`].

use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;

const HIGH_BASE: u32 = 0xF700;

/// The key for raw `bytes`.
pub fn key_from_bytes(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|&b| if b < 0x80 { b as char } else { char::from_u32(HIGH_BASE + u32::from(b)).unwrap() })
        .collect()
}

/// The raw bytes behind `key`. Chars that aren't part of a key (can't happen
/// for keys the engine made) are kept as their UTF-8 bytes.
pub fn key_to_bytes(key: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(key.len());
    for c in key.chars() {
        let cp = c as u32;
        if cp < 0x80 {
            out.push(cp as u8);
        } else if (HIGH_BASE + 0x80..=HIGH_BASE + 0xFF).contains(&cp) {
            out.push((cp - HIGH_BASE) as u8);
        } else {
            let mut buf = [0u8; 4];
            out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
        }
    }
    out
}

/// `key` as an argument or file name, byte for byte.
pub fn key_to_os(key: &str) -> OsString {
    OsString::from_vec(key_to_bytes(key))
}

/// The key for text typed by the user: its UTF-8 bytes.
pub fn key_from_text(text: &str) -> String {
    key_from_bytes(text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ascii_is_unchanged() {
        assert_eq!(key_from_bytes(b"dir/a file.txt"), "dir/a file.txt");
    }

    #[test]
    fn raw_bytes_round_trip() {
        let sjis = [0x93, 0xfa, 0x96, b'{', 0x8c, 0xea, b'.', b't', b'x', b't'];
        let key = key_from_bytes(&sjis);
        assert_eq!(key_to_bytes(&key), sjis);
        assert!(key.is_ascii() == false);
    }

    #[test]
    fn whitespace_like_bytes_survive_trim() {
        // 0x85 and 0xA0 are NEL and NBSP as Latin-1 chars; as keys they must
        // survive the parser's trim().
        let key = key_from_bytes(&[b'a', 0x85, 0xA0]);
        assert_eq!(key.trim(), key);
        assert_eq!(key_to_bytes(key.trim()), vec![b'a', 0x85, 0xA0]);
    }

    #[test]
    fn typed_text_becomes_its_utf8_bytes() {
        assert_eq!(key_to_bytes(&key_from_text("日本")), "日本".as_bytes());
    }
}
