//! The "Right-Click Menu in Files" window: how to get Nanago's entry in the
//! context menu of Files (Nautilus).
//!
//! The menu itself is a small nautilus-python extension (`data/nautilus/`).
//! The RPM installs it; a Flatpak can't install anything into the host's Files,
//! so there the window shows the steps for copying it out of the app, once. It
//! appears by itself the first time the Flatpak starts, and any time from the
//! main menu.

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
            "Nanago can add a “Nanago” entry to the right-click menu of Files, to compress \
             your selection or extract archives. A Flatpak can't change the system, so this \
             has to be done by hand, once.",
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
            "The “Nanago” entry in the right-click menu of Files comes with the installation. \
             If you don't see it, install the nautilus-python package and restart Files with \
             this command:",
        );
        content.append(&command_box("nautilus -q"));
    }

    let dialog = adw::AlertDialog::builder()
        .heading(gettext("Right-Click Menu in Files"))
        .body(body)
        .extra_child(&content)
        .build();
    dialog.add_response("close", &gettext("Close"));
    dialog.set_close_response("close");
    dialog.set_default_response(Some("close"));
    dialog.present(Some(parent));
}

/// In the Flatpak, show the window once, the first time the app starts.
pub fn maybe_show_hint(parent: &impl IsA<gtk::Widget>) {
    if !sandboxed() {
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
