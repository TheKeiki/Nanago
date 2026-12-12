//! Leftovers other systems put in archives: Mac resource forks and Finder
//! metadata, Windows thumbnail caches and folder settings.

use crate::listing::ArchiveEntry;
use crate::tree::prune_nested;

/// What "Clean" would remove from an archive.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JunkReport {
    /// In-archive paths to delete (a `__MACOSX` folder stands for everything in it).
    pub paths: Vec<String>,
    /// Files that would go, counting those inside junk folders.
    pub files: usize,
}

fn is_junk_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower == ".ds_store" || lower == "thumbs.db" || lower == "desktop.ini" || name.starts_with("._")
}

/// Find the junk in `entries`: `__MACOSX/` folders, `.DS_Store`, `._*`
/// (AppleDouble), `Thumbs.db` and `desktop.ini`.
pub fn find_junk(entries: &[ArchiveEntry]) -> JunkReport {
    let mut roots: Vec<String> = Vec::new();
    let mut files = 0;
    for entry in entries {
        let parts: Vec<&str> = entry.path.split('/').filter(|p| !p.is_empty()).collect();
        let root = if let Some(i) = parts.iter().position(|p| *p == "__MACOSX") {
            Some(parts[..=i].join("/"))
        } else {
            match parts.last() {
                Some(last) if !entry.is_dir && is_junk_name(last) => Some(parts.join("/")),
                _ => None,
            }
        };
        if let Some(root) = root {
            roots.push(root);
            if !entry.is_dir {
                files += 1;
            }
        }
    }
    roots.sort();
    roots.dedup();
    JunkReport { paths: prune_nested(&roots), files }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str) -> ArchiveEntry {
        ArchiveEntry { path: path.into(), size: 1, ..Default::default() }
    }

    fn dir(path: &str) -> ArchiveEntry {
        ArchiveEntry { path: path.into(), is_dir: true, ..Default::default() }
    }

    #[test]
    fn a_clean_archive_has_no_junk() {
        let r = find_junk(&[file("a.txt"), file("d/b.png"), dir("d")]);
        assert_eq!(r, JunkReport::default());
    }

    #[test]
    fn finds_each_kind() {
        let r = find_junk(&[
            file("p/.DS_Store"),
            file("p/._photo.jpg"),
            file("p/Thumbs.db"),
            file("p/DESKTOP.INI"),
            file("p/photo.jpg"),
        ]);
        assert_eq!(r.files, 4);
        assert_eq!(r.paths, vec!["p/.DS_Store", "p/._photo.jpg", "p/DESKTOP.INI", "p/Thumbs.db"]);
    }

    #[test]
    fn macosx_folder_stands_for_its_contents() {
        let r = find_junk(&[
            file("__MACOSX/p/._a.txt"),
            file("__MACOSX/p/._b.txt"),
            dir("__MACOSX"),
            file("p/a.txt"),
        ]);
        assert_eq!(r.paths, vec!["__MACOSX"]);
        assert_eq!(r.files, 2);
    }

    #[test]
    fn macosx_folder_not_listed_itself_still_counts() {
        let r = find_junk(&[file("x/__MACOSX/._a")]);
        assert_eq!(r.paths, vec!["x/__MACOSX"]);
    }

    #[test]
    fn junk_inside_a_junk_folder_is_not_listed_twice() {
        let r = find_junk(&[file("__MACOSX/.DS_Store"), file("__MACOSX/a/._b")]);
        assert_eq!(r.paths, vec!["__MACOSX"]);
        assert_eq!(r.files, 2);
    }
}
