use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::error::EngineError;
use crate::extract::CancelToken;
use crate::progress::ExtractProgress;
use crate::supervise::supervise;

/// Verify an archive's integrity via `7zz t`. `Ok(())` means "Everything is Ok";
/// a corrupt archive or bad password surfaces as an `Err`. Streams the same
/// `-bsp1 -bb1` progress `7zz x` does, and honours `cancel` the same way.
pub fn run_test(
    sevenzip: &Path,
    archive: &Path,
    password: Option<&str>,
    cancel: &CancelToken,
    on_progress: impl FnMut(&ExtractProgress),
) -> Result<(), EngineError> {
    let child = test_command(sevenzip, archive, password)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(EngineError::Spawn)?;
    supervise(child, cancel, on_progress)
}

/// Check `password` against one encrypted `entry` of `archive` via `7zz t`,
/// without extracting anything. `Ok(())` means the password opens that entry
/// (its data decrypts and passes its CRC); a wrong one is
/// [`EngineError::PasswordRequired`]. Pick `entry` with
/// [`crate::ArchiveListing::password_probe`] so the check stays cheap.
///
/// Blocking — run it on a worker thread.
pub fn check_password(
    sevenzip: &Path,
    archive: &Path,
    entry: &str,
    password: &str,
) -> Result<(), EngineError> {
    let mut cmd = check_password_command(sevenzip, archive, entry, password);
    if crate::supervise::debug_enabled() {
        eprintln!("[septima] check_password: {}", crate::compress::debug_argv(&cmd));
    }
    let output = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(EngineError::Spawn)?;

    if output.status.success() {
        return Ok(());
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let needs_password = |s: &str| {
        s.contains("Enter password") || s.contains("Wrong password") || s.contains("Data Error in encrypted")
    };
    if needs_password(&stdout) || needs_password(&stderr) {
        return Err(EngineError::PasswordRequired);
    }
    Err(EngineError::SevenZip {
        code: output.status.code(),
        stderr: stderr.into_owned(),
    })
}

/// `7zz t` of a single entry, not yet run (see [`check_password`]).
pub(crate) fn check_password_command(
    sevenzip: &Path,
    archive: &Path,
    entry: &str,
    password: &str,
) -> Command {
    let mut cmd = Command::new(sevenzip);
    cmd.arg("t")
        .arg(format!("-p{password}"))
        .arg("--")
        .arg(archive)
        .arg(crate::keys::key_to_os(entry));
    cmd
}

/// Delete `entries` (files or folders — a folder removes its contents too)
/// from `archive` via `7zz d`. A no-op if `entries` is empty.
pub fn run_delete(
    sevenzip: &Path,
    archive: &Path,
    entries: &[String],
    password: Option<&str>,
) -> Result<(), EngineError> {
    if entries.is_empty() {
        return Ok(());
    }
    run(delete_command(sevenzip, archive, entries, password))
}

/// Rename entries in `archive` via `7zz rn`, given `(old_path, new_path)`
/// pairs. A no-op if `renames` is empty.
pub fn run_rename(
    sevenzip: &Path,
    archive: &Path,
    renames: &[(String, String)],
    password: Option<&str>,
) -> Result<(), EngineError> {
    if renames.is_empty() {
        return Ok(());
    }
    run(rename_command(sevenzip, archive, renames, password))
}

/// Run `cmd` (stdin closed so a password prompt can't block) and map a
/// non-zero exit to the right `EngineError`.
fn run(mut cmd: Command) -> Result<(), EngineError> {
    let output = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(EngineError::Spawn)?;

    if output.status.success() {
        return Ok(());
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    if stdout.contains("Enter password") || stdout.contains("Wrong password") || stderr.contains("Wrong password") {
        return Err(EngineError::PasswordRequired);
    }
    Err(EngineError::SevenZip {
        code: output.status.code(),
        stderr: stderr.into_owned(),
    })
}

/// `7zz t`, not yet run (see [`run_test`]).
pub(crate) fn test_command(sevenzip: &Path, archive: &Path, password: Option<&str>) -> Command {
    let mut cmd = Command::new(sevenzip);
    cmd.arg("t").arg("-bsp1").arg("-bb1");
    if let Some(password) = password {
        cmd.arg(format!("-p{password}"));
    }
    cmd.arg("--").arg(archive);
    cmd
}

/// `7zz d`, not yet run (see [`run_delete`]).
pub(crate) fn delete_command(sevenzip: &Path, archive: &Path, entries: &[String], password: Option<&str>) -> Command {
    let mut cmd = Command::new(sevenzip);
    cmd.arg("d");
    if let Some(password) = password {
        cmd.arg(format!("-p{password}"));
    }
    cmd.arg("--").arg(archive);
    for entry in entries {
        cmd.arg(crate::keys::key_to_os(entry));
    }
    cmd
}

/// `7zz rn`, not yet run (see [`run_rename`]).
pub(crate) fn rename_command(
    sevenzip: &Path,
    archive: &Path,
    renames: &[(String, String)],
    password: Option<&str>,
) -> Command {
    let mut cmd = Command::new(sevenzip);
    cmd.arg("rn");
    if let Some(password) = password {
        cmd.arg(format!("-p{password}"));
    }
    cmd.arg("--").arg(archive);
    for (old, new) in renames {
        cmd.arg(crate::keys::key_to_os(old)).arg(crate::keys::key_to_os(new));
    }
    cmd
}

/// Add files or folders from disk to the root of an existing `archive` via
/// `7zz a`. Each item is stored under its own name (not its full disk path);
/// items from different folders are added one folder at a time.
pub fn run_append(
    sevenzip: &Path,
    archive: &Path,
    items: &[PathBuf],
    password: Option<&str>,
) -> Result<(), EngineError> {
    // 7zz runs from each item's folder, so the archive path must not depend
    // on the current directory.
    let archive = if archive.is_absolute() {
        archive.to_path_buf()
    } else {
        std::env::current_dir().map_err(EngineError::Spawn)?.join(archive)
    };
    let mut groups: Vec<(PathBuf, Vec<OsString>)> = Vec::new();
    for item in items {
        let Some(name) = item.file_name() else { continue };
        let parent = match item.parent() {
            Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
            _ => PathBuf::from("."),
        };
        match groups.iter_mut().find(|(p, _)| *p == parent) {
            Some((_, names)) => names.push(name.to_owned()),
            None => groups.push((parent, vec![name.to_owned()])),
        }
    }
    for (parent, names) in groups {
        run(append_command(sevenzip, &archive, &parent, &names, password))?;
    }
    Ok(())
}

/// `7zz a` from `parent`, not yet run (see [`run_append`]).
pub(crate) fn append_command(
    sevenzip: &Path,
    archive: &Path,
    parent: &Path,
    names: &[OsString],
    password: Option<&str>,
) -> Command {
    let mut cmd = Command::new(sevenzip);
    cmd.current_dir(parent).arg("a");
    if let Some(password) = password {
        cmd.arg(format!("-p{password}"));
    }
    cmd.arg("--").arg(archive);
    for name in names {
        cmd.arg(name);
    }
    cmd
}
