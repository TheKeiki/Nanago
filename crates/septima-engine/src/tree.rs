//! Folder tree built from a flat archive listing.
//!
//! `7zz l -slt` reports every entry as a full path, in archive order. Some
//! archives list their folders (sometimes at the *end*, as RAR does), others
//! never list them at all, so the parent folders are made up from the paths.
//! This is plain data with no UI types, so it is tested here and the GTK side
//! only turns it into rows.

use std::collections::{HashMap, HashSet};

use crate::listing::ArchiveEntry;

/// One row of the tree: a file, or a folder with its children.
#[derive(Debug, Clone)]
pub struct TreeNode {
    /// What the row shows. For a folder `size` and `packed_size` are the sums
    /// over everything inside it (`7zz` reports 0 for a folder). `path` is
    /// what to hand back to `7zz` — a folder's path also selects its subtree,
    /// whether or not the archive lists the folder itself.
    pub entry: ArchiveEntry,
    /// The folder isn't in the listing; it exists only because files live in it.
    pub synthetic: bool,
    /// Files inside this folder, at any depth (0 for a file).
    pub file_count: usize,
    /// Folders first, then files, each in case-insensitive name order.
    pub children: Vec<TreeNode>,
}

impl TreeNode {
    /// The last path component, which is what a tree row shows.
    pub fn name(&self) -> &str {
        name_of(&self.entry.path)
    }
}

/// The last component of an in-archive path.
pub fn name_of(path: &str) -> &str {
    path.trim_end_matches('/').rsplit('/').next().unwrap_or(path)
}

struct Raw {
    entry: ArchiveEntry,
    synthetic: bool,
    children: Vec<usize>,
}

/// Build the top-level nodes of the tree for `entries`.
pub fn build_tree(entries: &[ArchiveEntry]) -> Vec<TreeNode> {
    let mut arena: Vec<Raw> = Vec::new();
    let mut roots: Vec<usize> = Vec::new();
    // Folder path -> its node, so a folder met first as a parent of some file
    // and later as a listed entry (or the reverse) stays one node.
    let mut folders: HashMap<String, usize> = HashMap::new();

    fn attach(arena: &mut [Raw], roots: &mut Vec<usize>, parent: Option<usize>, idx: usize) {
        match parent {
            Some(p) => arena[p].children.push(idx),
            None => roots.push(idx),
        }
    }

    for entry in entries {
        let parts: Vec<&str> = entry.path.split('/').filter(|c| !c.is_empty()).collect();
        let Some((_, parents)) = parts.split_last() else {
            continue;
        };

        let mut parent: Option<usize> = None;
        for depth in 0..parents.len() {
            let folder_path = parts[..=depth].join("/");
            let idx = match folders.get(&folder_path) {
                Some(&idx) => idx,
                None => {
                    let idx = arena.len();
                    arena.push(Raw {
                        entry: ArchiveEntry { path: folder_path.clone(), is_dir: true, ..Default::default() },
                        synthetic: true,
                        children: Vec::new(),
                    });
                    folders.insert(folder_path, idx);
                    attach(&mut arena, &mut roots, parent, idx);
                    idx
                }
            };
            parent = Some(idx);
        }

        if entry.is_dir {
            let key = parts.join("/");
            if let Some(&idx) = folders.get(&key) {
                // Already made up from a child's path: keep its children,
                // take the real metadata.
                arena[idx].entry = entry.clone();
                arena[idx].synthetic = false;
            } else {
                let idx = arena.len();
                arena.push(Raw { entry: entry.clone(), synthetic: false, children: Vec::new() });
                folders.insert(key, idx);
                attach(&mut arena, &mut roots, parent, idx);
            }
        } else {
            let idx = arena.len();
            arena.push(Raw { entry: entry.clone(), synthetic: false, children: Vec::new() });
            attach(&mut arena, &mut roots, parent, idx);
        }
    }

    finish(&arena, &roots)
}

fn finish(arena: &[Raw], indices: &[usize]) -> Vec<TreeNode> {
    let mut nodes: Vec<TreeNode> = indices
        .iter()
        .map(|&i| {
            let raw = &arena[i];
            let children = finish(arena, &raw.children);
            let mut entry = raw.entry.clone();
            let mut file_count = 0;
            if entry.is_dir {
                entry.size = children.iter().map(|c| c.entry.size).sum();
                let packed: Vec<u64> = children.iter().filter_map(|c| c.entry.packed_size).collect();
                entry.packed_size = if packed.is_empty() { None } else { Some(packed.iter().sum()) };
                file_count = children
                    .iter()
                    .map(|c| if c.entry.is_dir { c.file_count } else { 1 })
                    .sum();
            }
            TreeNode { entry, synthetic: raw.synthetic, file_count, children }
        })
        .collect();
    nodes.sort_by(|a, b| {
        b.entry
            .is_dir
            .cmp(&a.entry.is_dir)
            .then_with(|| a.name().to_lowercase().cmp(&b.name().to_lowercase()))
            .then_with(|| a.name().cmp(b.name()))
    });
    nodes
}

/// Drop every path that lies inside another path of the same set, and any
/// repeats: selecting a folder and a file in it must act on the folder once.
/// Order is kept.
pub fn prune_nested(paths: &[String]) -> Vec<String> {
    let set: HashSet<&str> = paths.iter().map(String::as_str).collect();
    let mut seen: HashSet<&str> = HashSet::new();
    paths
        .iter()
        .filter(|p| {
            if !seen.insert(p.as_str()) {
                return false;
            }
            // Walk up the ancestors: any selected one swallows this path.
            let mut cut = p.len();
            while let Some(i) = p[..cut].rfind('/') {
                if set.contains(&p[..i]) {
                    return false;
                }
                cut = i;
            }
            true
        })
        .cloned()
        .collect()
}

/// Folders in the tree, at any depth (synthetic ones included).
pub fn count_folders(nodes: &[TreeNode]) -> usize {
    nodes
        .iter()
        .map(|n| usize::from(n.entry.is_dir) + count_folders(&n.children))
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str, size: u64) -> ArchiveEntry {
        ArchiveEntry { path: path.into(), size, packed_size: Some(size / 2), ..Default::default() }
    }

    fn dir(path: &str) -> ArchiveEntry {
        ArchiveEntry { path: path.into(), is_dir: true, ..Default::default() }
    }

    fn names(nodes: &[TreeNode]) -> Vec<&str> {
        nodes.iter().map(TreeNode::name).collect()
    }

    #[test]
    fn folders_are_made_up_when_the_listing_has_none() {
        let tree = build_tree(&[file("top/a/b/one.txt", 10), file("top/a/three.txt", 30), file("top/four.txt", 40)]);
        assert_eq!(names(&tree), ["top"]);
        assert!(tree[0].synthetic);
        assert_eq!(names(&tree[0].children), ["a", "four.txt"]); // folder first
        let a = &tree[0].children[0];
        assert_eq!(a.entry.path, "top/a");
        assert_eq!(names(&a.children), ["b", "three.txt"]);
        assert_eq!(a.children[0].entry.path, "top/a/b");
        assert_eq!(a.children[0].children[0].entry.path, "top/a/b/one.txt");
    }

    #[test]
    fn folders_listed_after_their_files_do_not_duplicate() {
        // RAR lists the folders at the end, after everything inside them.
        let tree = build_tree(&[
            file("Root/Bkp/m.pmx", 100),
            file("Root/s1.png", 50),
            dir("Root/Bkp"),
            dir("Root"),
        ]);
        assert_eq!(tree.len(), 1);
        assert!(!tree[0].synthetic);
        assert_eq!(names(&tree[0].children), ["Bkp", "s1.png"]);
        assert!(!tree[0].children[0].synthetic);
        assert_eq!(tree[0].children[0].children.len(), 1);
    }

    #[test]
    fn folders_listed_before_their_files_work_too() {
        let tree = build_tree(&[dir("a"), dir("a/b"), file("a/b/c.txt", 8), file("a/d.txt", 2)]);
        assert_eq!(tree.len(), 1);
        assert_eq!(names(&tree[0].children), ["b", "d.txt"]);
        assert_eq!(tree[0].file_count, 2);
    }

    #[test]
    fn folder_sizes_add_up_what_is_inside() {
        let tree = build_tree(&[file("r/x/a", 100), file("r/x/b", 50), file("r/y", 10), dir("r")]);
        let r = &tree[0];
        assert_eq!(r.entry.size, 160);
        assert_eq!(r.entry.packed_size, Some(80));
        assert_eq!(r.file_count, 3);
        assert_eq!(r.children[0].entry.size, 150); // x
        assert_eq!(r.children[0].file_count, 2);
    }

    #[test]
    fn folder_without_packed_sizes_shows_none() {
        let mut f = file("d/f", 5);
        f.packed_size = None;
        let tree = build_tree(&[f]);
        assert_eq!(tree[0].entry.packed_size, None);
    }

    #[test]
    fn real_folder_keeps_its_own_metadata() {
        let mut d = dir("r");
        d.modified = Some("2026-12-01 06:54:19".into());
        let tree = build_tree(&[file("r/f", 1), d]);
        assert_eq!(tree[0].entry.modified.as_deref(), Some("2026-12-01 06:54:19"));
    }

    #[test]
    fn order_is_folders_first_then_case_insensitive_names() {
        let tree = build_tree(&[file("b.txt", 1), file("A.txt", 1), dir("zeta"), dir("Alpha"), file("c.txt", 1)]);
        assert_eq!(names(&tree), ["Alpha", "zeta", "A.txt", "b.txt", "c.txt"]);
    }

    #[test]
    fn paths_with_spaces_and_non_ascii_stay_intact() {
        let tree = build_tree(&[file("Malfoid Ver 1.00/テクスチャ/Bla (v2).png", 3)]);
        assert_eq!(tree[0].name(), "Malfoid Ver 1.00");
        assert_eq!(tree[0].children[0].name(), "テクスチャ");
        assert_eq!(tree[0].children[0].children[0].entry.path, "Malfoid Ver 1.00/テクスチャ/Bla (v2).png");
    }

    #[test]
    fn flat_archives_stay_flat() {
        let tree = build_tree(&[file("a.txt", 1), file("b.txt", 2)]);
        assert_eq!(names(&tree), ["a.txt", "b.txt"]);
        assert!(tree.iter().all(|n| n.children.is_empty()));
    }

    #[test]
    fn empty_listing_gives_an_empty_tree() {
        assert!(build_tree(&[]).is_empty());
    }

    #[test]
    fn prune_drops_paths_inside_a_selected_folder() {
        let sel: Vec<String> = ["a", "a/b", "a/b/c.txt", "d.txt", "ab/x"].iter().map(|s| s.to_string()).collect();
        // "ab/x" is not inside "a": only whole path components count.
        assert_eq!(prune_nested(&sel), ["a", "d.txt", "ab/x"]);
    }

    #[test]
    fn prune_drops_repeats_and_keeps_order() {
        let sel: Vec<String> = ["z", "y", "z"].iter().map(|s| s.to_string()).collect();
        assert_eq!(prune_nested(&sel), ["z", "y"]);
    }

    #[test]
    fn counts_folders_at_every_depth() {
        let entries = vec![file("a/b/c.txt", 4), file("a/d.txt", 2), file("e.txt", 1)];
        let nodes = build_tree(&entries);
        assert_eq!(count_folders(&nodes), 2);
        assert_eq!(count_folders(&[]), 0);
    }
}
