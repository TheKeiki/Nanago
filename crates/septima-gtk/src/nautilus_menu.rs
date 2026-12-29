//! The "Right-Click Menu in GNOME Files" window: how to get Nanago's entry in
//! the context menu of Files (Nautilus).
//!
//! The menu itself is a small nautilus-python extension (`data/nautilus/`).
//! The RPM installs it; a Flatpak can't install anything into the host's Files,
//! so there the window shows the steps for copying it out of the app, once. It
//! appears by itself the first time the Flatpak starts in a GNOME session, and
//! any time from the main menu.
//!
//! Files only loads its extensions when it starts, so right after an install
//! the menu is missing until it is restarted: `files_restart_needed` notices
//! that and the main window offers the restart.

use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use adw::prelude::*;
use gtk::{gio, glib};

use crate::config;

fn gettext(s: &str) -> String {
    gettextrs::gettext(s)
}

/// Whether Nanago runs inside a Flatpak sandbox.
fn sandboxed() -> bool {
    Path::new("/.flatpak-info").exists()
}

/// Whether `XDG_CURRENT_DESKTOP` names a GNOME session: "GNOME", but also
/// "ubuntu:GNOME" or "GNOME-Classic:GNOME".
fn is_gnome(desktops: &str) -> bool {
    desktops.split(':').any(|d| d.eq_ignore_ascii_case("gnome"))
}

fn gnome_session() -> bool {
    std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| is_gnome(&d))
}

/// Whether a `nautilus` program is installed (outside a sandbox).
fn nautilus_installed() -> bool {
    std::env::var_os("PATH").is_some_and(|paths| {
        std::env::split_paths(&paths).any(|dir| dir.join("nautilus").is_file())
    })
}

/// Whether the right-click menu applies here. In the Flatpak there is no way
/// to tell what the host has, so it always does; natively, only with Files.
pub fn menu_available() -> bool {
    sandboxed() || nautilus_installed()
}

/// Seconds since the epoch at which a process started, from the `stat` of its
/// `/proc` entry: field 22 counts clock ticks since boot. The program name
/// (field 2) sits in parentheses and may hold spaces, so count from the last
/// `)`: the fields after it begin with field 3.
fn start_ticks(stat: &str) -> Option<u64> {
    stat.rsplit_once(')')?.1.split_whitespace().nth(19)?.parse().ok()
}

/// When the system booted, from `/proc/stat`.
fn boot_time(proc_stat: &str) -> Option<u64> {
    proc_stat.lines().find_map(|line| line.strip_prefix("btime ")?.trim().parse().ok())
}

/// The kernel's fixed unit for `start_ticks` (USER_HZ), the same on every
/// Linux architecture.
const TICKS_PER_SECOND: u64 = 100;

/// When this user's most recently started Files process began, if any runs.
fn files_started_at() -> Option<u64> {
    let boot = boot_time(&fs::read_to_string("/proc/stat").ok()?)?;
    let me = fs::metadata("/proc/self").ok()?.uid();
    let mut newest: Option<u64> = None;
    for entry in fs::read_dir("/proc").ok()?.flatten() {
        let numbered = entry.file_name().to_str().is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()));
        let dir = entry.path();
        if !numbered
            || fs::metadata(&dir).map_or(true, |m| m.uid() != me)
            || fs::read_to_string(dir.join("comm")).map_or(true, |c| c.trim() != "nautilus")
        {
            continue;
        }
        if let Some(ticks) = fs::read_to_string(dir.join("stat")).ok().as_deref().and_then(start_ticks) {
            let at = boot + ticks / TICKS_PER_SECOND;
            newest = Some(newest.map_or(at, |n| n.max(at)));
        }
    }
    newest
}

/// When the extension file was put in place: its inode change time, which an
/// install sets to now even when the package keeps the file's build date.
fn extension_installed_at() -> Option<u64> {
    let relative = "nautilus-python/extensions/nanago_nautilus.py";
    std::iter::once(glib::user_data_dir())
        .chain(glib::system_data_dirs())
        .filter_map(|dir| fs::metadata(dir.join(relative)).ok())
        .map(|meta| meta.ctime().max(0) as u64)
        .max()
}

/// Files running since before the extension arrived hasn't loaded it.
fn needs_restart(extension_installed: Option<u64>, files_started: Option<u64>) -> bool {
    matches!((extension_installed, files_started), (Some(ext), Some(files)) if files < ext)
}

/// Whether Files is running without the menu that is installed for it. Only
/// for a native install: the Flatpak's steps already end with a restart.
pub fn files_restart_needed() -> bool {
    !sandboxed() && needs_restart(extension_installed_at(), files_started_at())
}

/// Quit Files; it starts again by itself the next time something asks.
pub fn restart_files() {
    std::thread::spawn(|| {
        let _ = std::process::Command::new("nautilus").arg("-q").status();
    });
}

/// What to paste in a terminal to copy the extension out of the Flatpak and
/// restart Files. The app's files sit under `flatpak info -l`, so this needs
/// no permission from the sandbox.
fn copy_commands(app_id: &str) -> String {
    format!(
        "mkdir -p ~/.local/share/nautilus-python/extensions\n\
         cp \"$(flatpak info -l {app_id})/files/share/nautilus-python/extensions/nanago_nautilus.py\" ~/.local/share/nautilus-python/extensions/\n\
         nautilus -q"
    )
}

fn paragraph(text: &str) -> gtk::Label {
    gtk::Label::builder()
        .label(text)
        .wrap(true)
        .xalign(0.0)
        .max_width_chars(60)
        .build()
}

/// The commands in a selectable, monospace box with a Copy button under it.
fn command_box(commands: &str) -> gtk::Box {
    let code = gtk::Label::builder()
        .label(commands)
        .selectable(true)
        .wrap(true)
        .wrap_mode(gtk::pango::WrapMode::Char)
        .xalign(0.0)
        .margin_top(10)
        .margin_bottom(10)
        .margin_start(12)
        .margin_end(12)
        .css_classes(["monospace"])
        .build();
    let frame = gtk::Box::builder().css_classes(["card"]).build();
    frame.append(&code);

    let copy = gtk::Button::builder()
        .label(gettext("Copy"))
        .halign(gtk::Align::End)
        .build();
    let text = commands.to_owned();
    copy.connect_clicked(move |button| {
        button.clipboard().set_text(&text);
        button.set_label(&gettext("Copied"));
    });

    let column = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).build();
    column.append(&frame);
    column.append(&copy);
    column
}

pub fn present(parent: &impl IsA<gtk::Widget>) {
    let content = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(12).build();
    let body;
    if sandboxed() {
        body = gettext(
            "Nanago can add a “Nanago” entry to the right-click menu of GNOME Files \
             (Nautilus), to compress your selection or extract archives. A Flatpak can't \
             change the system, so this has to be done by hand, once. Other file managers \
             aren't supported yet.",
        );
        content.append(&paragraph(&format!(
            "1. {}",
            gettext(
                "Install the nautilus-python package from your distribution (on Fedora: \
                 sudo dnf install nautilus-python)."
            )
        )));
        content.append(&paragraph(&format!(
            "2. {}",
            gettext("Paste this in a terminal. It copies the extension and restarts Files:")
        )));
        content.append(&command_box(&copy_commands(config::APP_ID)));
        content.append(&paragraph(&gettext(
            "If the menu stops working after Nanago is updated, repeat step 2.",
        )));
    } else {
        body = gettext(
            "The “Nanago” entry in the right-click menu of GNOME Files (Nautilus) comes with \
             the installation. If you don't see it, install the nautilus-python package and \
             restart Files with this command:",
        );
        content.append(&command_box("nautilus -q"));
    }

    let dialog = adw::AlertDialog::builder()
        .heading(gettext("Right-Click Menu in GNOME Files"))
        .body(body)
        .extra_child(&content)
        .build();
    dialog.add_response("close", &gettext("Close"));
    dialog.set_close_response("close");
    dialog.set_default_response(Some("close"));
    dialog.present(Some(parent));
}

/// In the Flatpak, show the window once, the first time the app starts. Only
/// in a GNOME session: elsewhere it would be noise, and isn't marked as shown.
pub fn maybe_show_hint(parent: &impl IsA<gtk::Widget>) {
    if !sandboxed() || !gnome_session() {
        return;
    }
    // A plain `cargo run` has no installed schema; nothing to remember there.
    let has_schema = gio::SettingsSchemaSource::default()
        .and_then(|source| source.lookup(config::APP_ID, true))
        .is_some_and(|schema| schema.has_key("nautilus-hint-shown"));
    if !has_schema {
        return;
    }
    let settings = gio::Settings::new(config::APP_ID);
    if settings.boolean("nautilus-hint-shown") {
        return;
    }
    let _ = settings.set_boolean("nautilus-hint-shown", true);
    let parent = parent.clone().upcast::<gtk::Widget>();
    glib::idle_add_local_once(move || present(&parent));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gnome_sessions_are_told_apart() {
        assert!(is_gnome("GNOME"));
        assert!(is_gnome("ubuntu:GNOME"));
        assert!(is_gnome("GNOME-Classic:GNOME"));
        assert!(!is_gnome("KDE"));
        assert!(!is_gnome("X-Cinnamon"));
        assert!(!is_gnome("Hyprland"));
        assert!(!is_gnome("COSMIC"));
        assert!(!is_gnome("GNOME-Flashback"));
        assert!(!is_gnome(""));
    }

    #[test]
    fn start_time_is_field_22_even_when_the_name_has_spaces() {
        let stat = "1234 (nautilus) S 1 1234 1234 0 -1 4194560 100 0 0 0 5 3 0 0 20 0 4 0 987654 1000000 500 18446744073709551615";
        assert_eq!(start_ticks(stat), Some(987654));
        let odd = "55 (Web Content) (x)) S 1 55 55 0 -1 4194560 100 0 0 0 5 3 0 0 20 0 4 0 4242 1000000 500 1";
        assert_eq!(start_ticks(odd), Some(4242));
        assert_eq!(start_ticks("garbage"), None);
        assert_eq!(start_ticks("1 (a) S 1 2"), None);
    }

    #[test]
    fn boot_time_comes_from_btime() {
        assert_eq!(boot_time("cpu 1 2 3\nbtime 1798000000\nprocesses 99\n"), Some(1798000000));
        assert_eq!(boot_time("cpu 1 2 3\n"), None);
    }

    #[test]
    fn only_a_files_older_than_the_extension_needs_a_restart() {
        assert!(needs_restart(Some(200), Some(100)));
        assert!(!needs_restart(Some(100), Some(200)));
        assert!(!needs_restart(Some(100), Some(100)));
        // Nothing installed, or Files not running: nothing to say.
        assert!(!needs_restart(None, Some(100)));
        assert!(!needs_restart(Some(100), None));
        assert!(!needs_restart(None, None));
    }

    #[test]
    fn the_copy_commands_point_at_this_apps_files() {
        let commands = copy_commands("io.github.TheKeiki.Nanago");
        let lines: Vec<&str> = commands.lines().collect();
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0], "mkdir -p ~/.local/share/nautilus-python/extensions");
        assert!(lines[1].starts_with("cp \"$(flatpak info -l io.github.TheKeiki.Nanago)/files/"));
        assert!(lines[1].ends_with(" ~/.local/share/nautilus-python/extensions/"));
        assert_eq!(lines[2], "nautilus -q");
    }
}
