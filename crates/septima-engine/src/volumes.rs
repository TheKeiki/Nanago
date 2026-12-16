//! Multi-volume (split) archives: which files make up the set, which one 7zz
//! must be given, and which part is missing.
//!
//! Recognised by file name only — the text 7zz prints for a missing part is
//! just "Unexpected end of archive", which names nothing:
//!
//! * `name.7z.001`, `name.zip.001`, `name.001` … — numbered parts
//! * `name.part1.rar`, `name.part01.rar` … — numbered RAR parts
//! * `name.rar` + `name.r00`, `name.r01` … (then `s00` …) — old-style RAR
//! * `name.z01`, `name.z02` … + `name.zip` — split zip (the `.zip` is last)
//!
//! 7zz opens a set from its first part (the `.zip` for a split zip), however
//! the user picked it.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// How far past the last consecutive part to look for stragglers when
/// deciding whether a part is missing from the middle of the set.
const GAP_SCAN: usize = 100;
/// Upper bound on parts walked, so a pathological folder can't loop.
const MAX_PARTS: usize = 100_000;

/// The files of one multi-volume archive, as found on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VolumeSet {
    /// What to hand to 7zz: the first part (the `.zip` for a split zip),
    /// whether or not it exists.
    pub open_path: PathBuf,
    /// The parts that exist, in order, up to the first absent one.
    pub present: Vec<PathBuf>,
    /// The first part missing while later ones exist — a part certainly
    /// absent, known from names alone.
    pub gap: Option<PathBuf>,
    /// The part that would follow the last present one. Only meaningful as
    /// "the missing part" once opening the archive has failed: with the last
    /// part absent, the names alone can't tell the set is incomplete.
    pub next: PathBuf,
}

/// The multi-volume set `path` belongs to, or `None` for an ordinary file.
pub fn volume_set(path: &Path) -> Option<VolumeSet> {
    let dir = path.parent().unwrap_or_else(|| Path::new(""));
    let name = path.file_name()?.to_str()?;
    numbered(dir, name)
        .or_else(|| rar_part(dir, name))
        .or_else(|| old_rar(dir, name))
        .or_else(|| split_zip(dir, name))
}

/// `paths` with each member of a multi-volume set replaced by the file 7zz
/// opens, and repeats dropped: picking every part of one archive means one
/// archive, not several broken ones. Order is kept.
pub fn collapse_volume_sets(paths: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut seen: HashSet<PathBuf> = HashSet::new();
    paths
        .into_iter()
        .map(|p| volume_set(&p).map(|set| set.open_path).unwrap_or(p))
        .filter(|p| seen.insert(p.clone()))
        .collect()
}

/// Walk a numbered sequence: `candidate(i)` is the i-th part (0 = first),
/// `picked` the index of the part the user chose.
fn sequence(candidate: impl Fn(usize) -> PathBuf, picked: usize) -> VolumeSet {
    let mut present = Vec::new();
    let mut i = 0;
    while i < MAX_PARTS && candidate(i).is_file() {
        present.push(candidate(i));
        i += 1;
    }
    let next = candidate(i);
    let straggler = picked > i || (i + 1..=i + GAP_SCAN).any(|j| candidate(j).is_file());
    VolumeSet {
        open_path: candidate(0),
        gap: straggler.then(|| next.clone()),
        present,
        next,
    }
}

/// `name.7z.001`, `name.zip.001`, `name.001`.
fn numbered(dir: &Path, name: &str) -> Option<VolumeSet> {
    let (stem, digits) = name.rsplit_once('.')?;
    if digits.len() < 3 || !digits.bytes().all(|b| b.is_ascii_digit()) || stem.is_empty() {
        return None;
    }
    let width = digits.len();
    let picked: usize = digits.parse().ok()?;
    let stem = stem.to_owned();
    let dir = dir.to_owned();
    Some(sequence(
        move |i| dir.join(format!("{stem}.{:0width$}", i + 1)),
        picked.checked_sub(1)?,
    ))
}

/// `name.part1.rar`, `name.part01.rar`.
fn rar_part(dir: &Path, name: &str) -> Option<VolumeSet> {
    let lower = name.to_ascii_lowercase();
    let without_ext = lower.strip_suffix(".rar")?;
    let at = without_ext.rfind(".part")?;
    let digits = &without_ext[at + 5..];
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let width = digits.len();
    let picked: usize = digits.parse().ok()?;
    // Offsets are valid in `name` too: ASCII lowercasing keeps every length.
    let prefix = name[..at].to_owned();
    let word = name[at + 1..at + 5].to_owned(); // "part", in the file's own case
    let ext = name[name.len() - 3..].to_owned(); // "rar", in the file's own case
    let dir = dir.to_owned();
    Some(sequence(
        move |i| dir.join(format!("{prefix}.{word}{:0width$}.{ext}", i + 1)),
        picked.checked_sub(1)?,
    ))
}

/// `name.rar` + `name.r00`, `name.r01` … (then `s00` …).
fn old_rar(dir: &Path, name: &str) -> Option<VolumeSet> {
    let (base, ext) = name.rsplit_once('.')?;
    let lower = ext.to_ascii_lowercase();
    let upper = ext.chars().all(|c| !c.is_ascii_lowercase());
    let picked = if lower == "rar" {
        0
    } else {
        let bytes = lower.as_bytes();
        let letter_ok = bytes.len() == 3 && (b'r'..=b's').contains(&bytes[0]);
        if !letter_ok || !bytes[1..].iter().all(u8::is_ascii_digit) {
            return None;
        }
        1 + usize::from(bytes[0] - b'r') * 100 + lower[1..].parse::<usize>().ok()?
    };
    let base = base.to_owned();
    let dir = dir.to_owned();
    let candidate = move |i: usize| {
        let ext = if i == 0 {
            "rar".to_owned()
        } else {
            let j = i - 1;
            let letter = char::from(b'r' + (j / 100) as u8);
            format!("{letter}{:02}", j % 100)
        };
        dir.join(format!("{base}.{}", if upper { ext.to_ascii_uppercase() } else { ext }))
    };
    // A lone `name.rar` is an ordinary archive, not a set.
    if picked == 0 && !candidate(1).is_file() {
        return None;
    }
    Some(sequence(candidate, picked))
}

/// `name.z01`, `name.z02` … + `name.zip` (the `.zip` is the last part).
fn split_zip(dir: &Path, name: &str) -> Option<VolumeSet> {
    let (base, ext) = name.rsplit_once('.')?;
    let lower = ext.to_ascii_lowercase();
    let upper = ext.chars().all(|c| !c.is_ascii_lowercase());
    let case = move |s: String| if upper { s.to_ascii_uppercase() } else { s };
    let dir = dir.to_owned();
    let part = {
        let (base, dir, case) = (base.to_owned(), dir.clone(), case.clone());
        move |n: usize| dir.join(format!("{base}.{}", case(format!("z{n:02}"))))
    };
    let zip = dir.join(format!("{base}.{}", case("zip".to_owned())));

    let picked = if lower == "zip" {
        // Only a set if a first part sits next to it.
        if !part(1).is_file() {
            return None;
        }
        None
    } else {
        let digits = lower.strip_prefix('z')?;
        if digits.len() < 2 || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        Some(digits.parse::<usize>().ok()?)
    };

    let mut present = Vec::new();
    let mut n = 1;
    while n < MAX_PARTS && part(n).is_file() {
        present.push(part(n));
        n += 1;
    }
    let missing_z = part(n);
    let straggler = picked.is_some_and(|p| p > n) || (n + 1..=n + GAP_SCAN).any(|j| part(j).is_file());
    let zip_present = zip.is_file();
    if zip_present {
        present.push(zip.clone());
    }
    Some(VolumeSet {
        open_path: zip.clone(),
        present,
        gap: straggler.then(|| missing_z.clone()),
        // Without the .zip the set can't open; with it, the next numbered part
        // is what a failed open would most likely be missing.
        next: if zip_present { missing_z } else { zip },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn scratch(tag: &str, files: &[&str]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("nanago-vol-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        for f in files {
            fs::write(dir.join(f), b"x").unwrap();
        }
        dir
    }

    fn names(paths: &[PathBuf]) -> Vec<String> {
        paths.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect()
    }

    #[test]
    fn ordinary_files_are_not_sets() {
        let dir = scratch("plain", &["a.7z", "b.zip", "c.rar", "d.tar.gz", "e.01"]);
        for f in ["a.7z", "b.zip", "c.rar", "d.tar.gz", "e.01"] {
            assert_eq!(volume_set(&dir.join(f)), None, "{f}");
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn numbered_parts_open_from_the_first_whichever_is_picked() {
        let dir = scratch("num", &["x.7z.001", "x.7z.002", "x.7z.003"]);
        let set = volume_set(&dir.join("x.7z.002")).unwrap();
        assert_eq!(set.open_path, dir.join("x.7z.001"));
        assert_eq!(names(&set.present), ["x.7z.001", "x.7z.002", "x.7z.003"]);
        assert_eq!(set.gap, None);
        assert_eq!(set.next, dir.join("x.7z.004"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_missing_middle_part_is_a_gap() {
        let dir = scratch("gap", &["x.zip.001", "x.zip.003"]);
        let set = volume_set(&dir.join("x.zip.003")).unwrap();
        assert_eq!(names(&set.present), ["x.zip.001"]);
        assert_eq!(set.gap, Some(dir.join("x.zip.002")));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_missing_first_part_is_a_gap() {
        let dir = scratch("first", &["x.7z.002"]);
        let set = volume_set(&dir.join("x.7z.002")).unwrap();
        assert!(set.present.is_empty());
        assert_eq!(set.open_path, dir.join("x.7z.001"));
        assert_eq!(set.gap, Some(dir.join("x.7z.001")));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_missing_last_part_is_only_known_as_next() {
        let dir = scratch("tail", &["x.7z.001", "x.7z.002"]);
        let set = volume_set(&dir.join("x.7z.001")).unwrap();
        assert_eq!(set.gap, None);
        assert_eq!(set.next, dir.join("x.7z.003"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn rar_parts_keep_their_zero_padding_and_case() {
        let dir = scratch("part", &["Movie.part01.rar", "Movie.part02.rar", "Movie.part03.rar"]);
        let set = volume_set(&dir.join("Movie.part03.rar")).unwrap();
        assert_eq!(set.open_path, dir.join("Movie.part01.rar"));
        assert_eq!(set.present.len(), 3);
        assert_eq!(set.next, dir.join("Movie.part04.rar"));

        let dir2 = scratch("part1", &["m.part1.rar", "m.part2.rar"]);
        let set = volume_set(&dir2.join("m.part2.rar")).unwrap();
        assert_eq!(set.open_path, dir2.join("m.part1.rar"));
        assert_eq!(set.next, dir2.join("m.part3.rar"));
        fs::remove_dir_all(dir).unwrap();
        fs::remove_dir_all(dir2).unwrap();
    }

    #[test]
    fn old_style_rar_sets_open_from_the_rar() {
        let dir = scratch("old", &["m.rar", "m.r00", "m.r01"]);
        for picked in ["m.rar", "m.r00", "m.r01"] {
            let set = volume_set(&dir.join(picked)).unwrap();
            assert_eq!(set.open_path, dir.join("m.rar"), "{picked}");
            assert_eq!(names(&set.present), ["m.rar", "m.r00", "m.r01"], "{picked}");
            assert_eq!(set.next, dir.join("m.r02"));
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn old_style_rar_rolls_over_to_s00_after_r99() {
        let dir = scratch("roll", &["m.rar"]);
        let set = volume_set(&dir.join("m.s00")).unwrap();
        assert_eq!(set.open_path, dir.join("m.rar"));
        assert!(set.gap.is_some());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn split_zip_opens_from_the_zip() {
        let dir = scratch("zip", &["z.z01", "z.z02", "z.zip"]);
        for picked in ["z.z01", "z.z02", "z.zip"] {
            let set = volume_set(&dir.join(picked)).unwrap();
            assert_eq!(set.open_path, dir.join("z.zip"), "{picked}");
            assert_eq!(names(&set.present), ["z.z01", "z.z02", "z.zip"], "{picked}");
            assert_eq!(set.gap, None);
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn split_zip_without_its_zip_names_it_as_missing() {
        let dir = scratch("zipless", &["z.z01", "z.z02"]);
        let set = volume_set(&dir.join("z.z01")).unwrap();
        assert_eq!(set.open_path, dir.join("z.zip"));
        assert_eq!(set.next, dir.join("z.zip"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn split_zip_with_a_hole_is_a_gap() {
        let dir = scratch("ziphole", &["z.z01", "z.z03", "z.zip"]);
        let set = volume_set(&dir.join("z.zip")).unwrap();
        assert_eq!(set.gap, Some(dir.join("z.z02")));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn picking_every_part_means_one_archive() {
        let dir = scratch("collapse", &["x.7z.001", "x.7z.002", "y.7z", "m.part1.rar", "m.part2.rar"]);
        let picked = vec![
            dir.join("x.7z.002"),
            dir.join("x.7z.001"),
            dir.join("y.7z"),
            dir.join("m.part2.rar"),
            dir.join("m.part1.rar"),
        ];
        assert_eq!(
            names(&collapse_volume_sets(picked)),
            ["x.7z.001", "y.7z", "m.part1.rar"]
        );
        fs::remove_dir_all(dir).unwrap();
    }
}
