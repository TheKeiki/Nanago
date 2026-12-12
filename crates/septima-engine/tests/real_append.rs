//! Integration tests: `run_append` and junk removal against a *real* `7zz`.
//!
//! Ignored by default (spawns 7zz). Run with:
//!   cargo test -p septima-engine --test real_append -- --ignored --nocapture

use septima_engine::{find_junk, list_archive, run_append, run_delete, sevenzip_path};

fn scratch(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("septima-append-test-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn names(archive: &std::path::Path) -> Vec<String> {
    let listing = list_archive(&sevenzip_path(), archive, None).unwrap();
    listing.entries.iter().map(|e| e.path.clone()).collect()
}

fn seed(dir: &std::path::Path, ext: &str) -> std::path::PathBuf {
    let first = dir.join("first.txt");
    std::fs::write(&first, b"one").unwrap();
    let archive = dir.join(format!("test.{ext}"));
    run_append(&sevenzip_path(), &archive, &[first], None).unwrap();
    archive
}

#[test]
#[ignore = "spawns real 7zz"]
fn appends_files_and_folders_by_their_own_name() {
    for ext in ["7z", "zip"] {
        let dir = scratch(&format!("add-{ext}"));
        let archive = seed(&dir, ext);

        let other = dir.join("elsewhere");
        std::fs::create_dir_all(other.join("pics")).unwrap();
        std::fs::write(other.join("pics/a.png"), b"png").unwrap();
        std::fs::write(other.join("second.txt"), b"two").unwrap();

        // Items from two different folders, one of them a directory.
        let items = vec![other.join("second.txt"), other.join("pics"), dir.join("first.txt")];
        run_append(&sevenzip_path(), &archive, &items, None).unwrap();

        let n = names(&archive);
        assert!(n.contains(&"first.txt".to_string()), "{ext}: {n:?}");
        assert!(n.contains(&"second.txt".to_string()), "{ext}: {n:?}");
        assert!(n.contains(&"pics/a.png".to_string()), "{ext}: {n:?}");
        assert!(!n.iter().any(|p| p.contains("elsewhere")), "{ext}: {n:?}");

        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[test]
#[ignore = "spawns real 7zz"]
fn cleaning_removes_mac_and_windows_leftovers() {
    for ext in ["7z", "zip"] {
        let dir = scratch(&format!("clean-{ext}"));
        let src = dir.join("src");
        std::fs::create_dir_all(src.join("proj")).unwrap();
        std::fs::create_dir_all(src.join("__MACOSX/proj")).unwrap();
        std::fs::write(src.join("proj/a.txt"), b"a").unwrap();
        std::fs::write(src.join("proj/.DS_Store"), b"x").unwrap();
        std::fs::write(src.join("proj/Thumbs.db"), b"x").unwrap();
        std::fs::write(src.join("__MACOSX/proj/._a.txt"), b"x").unwrap();

        let archive = dir.join(format!("junk.{ext}"));
        run_append(
            &sevenzip_path(),
            &archive,
            &[src.join("proj"), src.join("__MACOSX")],
            None,
        )
        .unwrap();

        let listing = list_archive(&sevenzip_path(), &archive, None).unwrap();
        let report = find_junk(&listing.entries);
        assert_eq!(report.files, 3, "{ext}: {report:?}");
        run_delete(&sevenzip_path(), &archive, &report.paths, None).unwrap();

        let left = names(&archive);
        assert!(left.contains(&"proj/a.txt".to_string()), "{ext}: {left:?}");
        assert!(!left.iter().any(|p| p.contains("MACOSX") || p.contains(".DS_Store") || p.contains("Thumbs")), "{ext}: {left:?}");

        std::fs::remove_dir_all(&dir).unwrap();
    }
}
