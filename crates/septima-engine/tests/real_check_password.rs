//! Integration tests: `check_password` and `ArchiveListing::password_probe`
//! against a real `7zz`.
//!
//! The password-at-open flow lists an archive, finds its smallest encrypted
//! file, and tests the typed password against just that one entry. A zip (any
//! cipher) lists its names without a password, so it is the case that needs
//! this; a 7z with plain headers behaves the same way.
//!
//! Ignored by default (spawns 7zz). Run with:
//!   cargo test -p septima-engine --test real_check_password -- --ignored --nocapture

use septima_engine::{
    check_password, list_archive, new_cancel_token, run_add, sevenzip_path, CompressionRequest,
    EngineError,
};

const PW: &str = "CorrectPass123";

fn scratch(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("septima-checkpw-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// An encrypted archive holding a small and a large file, so the probe has a
/// real choice to make.
fn build(dir: &std::path::Path, name: &str, format: &str) -> std::path::PathBuf {
    let small = dir.join("small.txt");
    let large = dir.join("large.bin");
    std::fs::write(&small, b"small confidential file").unwrap();
    std::fs::write(&large, vec![b'x'; 200_000]).unwrap();
    let archive = dir.join(name);
    let mut req = CompressionRequest::new(archive.clone(), vec![small, large], format);
    req.password = Some(PW.into());
    run_add(&sevenzip_path(), &req, &new_cancel_token(), |_| {}).unwrap();
    archive
}

#[test]
#[ignore = "spawns real 7zz"]
fn probe_picks_the_smallest_encrypted_file_and_the_right_password_passes() {
    let dir = scratch("right");
    for (name, fmt) in [("a.zip", "zip"), ("a.7z", "7z")] {
        let archive = build(&dir, name, fmt);
        let listing = list_archive(&sevenzip_path(), &archive, None).unwrap();
        assert!(listing.needs_password(), "{name} should need a password");
        let probe = listing.password_probe().unwrap();
        assert_eq!(probe.path, "small.txt", "{name}: probe should be the small file");
        check_password(&sevenzip_path(), &archive, &probe.path, PW)
            .unwrap_or_else(|e| panic!("{name}: right password rejected: {e}"));
    }
}

#[test]
#[ignore = "spawns real 7zz"]
fn wrong_password_is_password_required() {
    let dir = scratch("wrong");
    for (name, fmt) in [("a.zip", "zip"), ("a.7z", "7z")] {
        let archive = build(&dir, name, fmt);
        let listing = list_archive(&sevenzip_path(), &archive, None).unwrap();
        let probe = listing.password_probe().unwrap();
        let result = check_password(&sevenzip_path(), &archive, &probe.path, "not-the-password");
        assert!(
            matches!(result, Err(EngineError::PasswordRequired)),
            "{name}: wrong password should be PasswordRequired, got {result:?}"
        );
    }
}

#[test]
#[ignore = "spawns real 7zz"]
fn plain_archive_needs_no_password() {
    let dir = scratch("plain");
    let input = dir.join("plain.txt");
    std::fs::write(&input, b"nothing secret here").unwrap();
    let archive = dir.join("plain.zip");
    let req = CompressionRequest::new(archive.clone(), vec![input], "zip");
    run_add(&sevenzip_path(), &req, &new_cancel_token(), |_| {}).unwrap();
    let listing = list_archive(&sevenzip_path(), &archive, None).unwrap();
    assert!(!listing.needs_password());
}
