//! A ZIP whose names are stored as raw Shift-JIS (no UTF-8 flag): listing,
//! extracting and deleting must work with the bytes `7zz` prints.
//!
//! Ignored by default (spawns 7zz). Run with:
//!   cargo test -p septima-engine --test real_legacy_names -- --ignored --nocapture

use std::os::unix::ffi::OsStrExt;

use septima_engine::{
    key_to_bytes, list_archive, new_cancel_token, run_delete, run_extract, run_rename, sevenzip_path,
    ExtractRequest,
};

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/sjis.zip");

// 日本語.txt, テクスチャ/髪.png and テクスチャ/メモ.txt in CP932.
const NIHONGO: &[u8] = b"\x93\xfa\x96{\x8c\xea.txt";
const TEXTURE_DIR: &[u8] = b"\x83e\x83N\x83X\x83`\x83\x83";

fn scratch(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("septima-legacy-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn copy_fixture(dir: &std::path::Path) -> std::path::PathBuf {
    let copy = dir.join("sjis.zip");
    std::fs::copy(FIXTURE, &copy).unwrap();
    copy
}

#[test]
#[ignore = "spawns real 7zz"]
fn listing_keeps_the_raw_bytes() {
    let listing = list_archive(&sevenzip_path(), std::path::Path::new(FIXTURE), None).unwrap();
    let raw: Vec<Vec<u8>> = listing.entries.iter().map(|e| key_to_bytes(&e.path)).collect();
    assert!(raw.iter().any(|r| r == NIHONGO), "{raw:?}");
    assert!(raw.iter().any(|r| r.starts_with(TEXTURE_DIR)), "{raw:?}");
}

#[test]
#[ignore = "spawns real 7zz"]
fn extracting_by_key_finds_the_entry() {
    let dir = scratch("extract");
    let listing = list_archive(&sevenzip_path(), std::path::Path::new(FIXTURE), None).unwrap();
    let key = listing.entries.iter().find(|e| key_to_bytes(&e.path) == NIHONGO).unwrap().path.clone();

    let mut req = ExtractRequest::new(FIXTURE, dir.join("out"));
    req.entries = vec![key];
    run_extract(&sevenzip_path(), &req, &new_cancel_token(), |_| {}).unwrap();

    let names: Vec<Vec<u8>> = std::fs::read_dir(dir.join("out"))
        .unwrap()
        .map(|e| e.unwrap().file_name().as_bytes().to_vec())
        .collect();
    assert_eq!(names, vec![NIHONGO.to_vec()]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
#[ignore = "spawns real 7zz"]
fn deleting_and_renaming_by_key_work() {
    let dir = scratch("edit");
    let archive = copy_fixture(&dir);
    let listing = list_archive(&sevenzip_path(), &archive, None).unwrap();
    let key = listing.entries.iter().find(|e| key_to_bytes(&e.path) == NIHONGO).unwrap().path.clone();

    // A synthetic-or-listed folder key removes everything inside it.
    let folder = listing
        .entries
        .iter()
        .find(|e| key_to_bytes(&e.path).starts_with(TEXTURE_DIR))
        .map(|e| {
            let bytes = key_to_bytes(&e.path);
            septima_engine::key_from_bytes(&bytes[..TEXTURE_DIR.len()])
        })
        .unwrap();
    run_delete(&sevenzip_path(), &archive, &[folder], None).unwrap();
    let after = list_archive(&sevenzip_path(), &archive, None).unwrap();
    assert_eq!(after.entries.len(), 1, "{:?}", after.entries);

    run_rename(
        &sevenzip_path(),
        &archive,
        &[(key, septima_engine::key_from_text("renamed.txt"))],
        None,
    )
    .unwrap();
    let last = list_archive(&sevenzip_path(), &archive, None).unwrap();
    assert_eq!(last.entries[0].path, "renamed.txt");
    std::fs::remove_dir_all(&dir).unwrap();
}
