# Nanago — right-click menu for Nautilus (Files).
#
# Needs nautilus-python (Nautilus extension API 4.x). One self-contained file:
# the RPM puts it in the system extensions folder, and for the Flatpak it is
# copied by hand to ~/.local/share/nautilus-python/extensions/ (the app shows
# the steps), because a Flatpak cannot install anything into the host's Files.
#
# SPDX-License-Identifier: GPL-3.0-or-later

import os
import shutil
import subprocess
import time

from gi.repository import Gio, GObject, Nautilus

# Bump when the file changes in a way the app should tell people to update.
EXTENSION_VERSION = 1

APP_IDS = ("io.github.TheKeiki.Nanago", "io.github.TheKeiki.Nanago.Devel")

# Used only when Nanago's own .desktop file can't be found (Flatpak exports
# are not always on the host's XDG_DATA_DIRS).
FALLBACK_TYPES = (
    "application/x-7z-compressed",
    "application/zip",
    "application/vnd.rar",
    "application/x-rar",
    "application/x-tar",
    "application/gzip",
    "application/x-xz",
    "application/zstd",
)

# Menu texts. English is the key; Spanish follows the app's own wording.
TRANSLATIONS = {
    "es": {
        "Compress…": "Comprimir…",
        "Extract Here": "Extraer aquí",
        "Extract to “{}”": "Extraer en «{}»",
        "Extract Each to Its Own Folder": "Extraer cada uno en su carpeta",
        "Compress the selection with Nanago": "Comprimir la selección con Nanago",
        "Extract next to the archive": "Extraer junto al comprimido",
        "Extract into a folder named after the archive": "Extraer en una carpeta con el nombre del comprimido",
    },
}


def language():
    """Nanago's own language setting when it can be read (a native install),
    otherwise the session's language."""
    source = Gio.SettingsSchemaSource.get_default()
    if source is not None:
        for app_id in APP_IDS:
            schema = source.lookup(app_id, True)
            if schema is not None and schema.has_key("language"):
                return Gio.Settings.new(app_id).get_string("language")
    for var in ("LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"):
        value = os.environ.get(var)
        if value:
            return "es" if value.startswith("es") else "en"
    return "en"


def tr(text):
    return TRANSLATIONS.get(language(), {}).get(text, text)


# --- How to start Nanago ------------------------------------------------------

_flatpak_cache = (0.0, None)


def native_command():
    """The installed `nanago` program, if there is one."""
    found = shutil.which("nanago")
    if found:
        return found
    local = os.path.expanduser("~/.local/bin/nanago")
    return local if os.access(local, os.X_OK) else None


def flatpak_app():
    """The Nanago Flatpak's app id, if it is installed. Remembered for a
    minute: asking Flatpak takes a moment, and menus open often."""
    global _flatpak_cache
    stamp, value = _flatpak_cache
    if time.monotonic() - stamp < 60:
        return value
    value = None
    if shutil.which("flatpak"):
        for app_id in APP_IDS:
            try:
                done = subprocess.run(
                    ["flatpak", "info", app_id],
                    stdout=subprocess.DEVNULL,
                    stderr=subprocess.DEVNULL,
                    timeout=5,
                )
            except (OSError, subprocess.TimeoutExpired):
                break
            if done.returncode == 0:
                value = app_id
                break
    _flatpak_cache = (time.monotonic(), value)
    return value


def launcher():
    """('native', path) or ('flatpak', app id); the program wins when both
    exist. None when Nanago isn't installed either way."""
    command = native_command()
    if command:
        return ("native", command)
    app_id = flatpak_app()
    if app_id:
        return ("flatpak", app_id)
    return None


def build_argv(how, paths, add=False, dest=None):
    """The command line for Nanago. In the Flatpak, what sits between two `@@`
    is handed to the sandbox through the document portal: files, and folders
    with write access, which is how "Extract Here" can write next to an archive
    without the app having access to the whole home folder."""
    kind, target = how
    if kind == "native":
        argv = [target]
        if add:
            argv.append("--add")
        if dest:
            argv += ["--extract-to", dest]
        return argv + ["--"] + list(paths)
    argv = ["flatpak", "run", "--file-forwarding", target]
    if add:
        argv.append("--add")
    if dest:
        argv += ["--extract-to", "@@", dest, "@@"]
    return argv + ["@@"] + list(paths) + ["@@"]


def run(argv):
    try:
        Gio.Subprocess.new(
            argv, Gio.SubprocessFlags.STDOUT_SILENCE | Gio.SubprocessFlags.STDERR_SILENCE
        )
    except Exception as err:  # never let a failed launch break Files
        print(f"nanago_nautilus: couldn't start {argv[0]}: {err}")


# --- Folders for "Extract to …" -------------------------------------------------


def folder_name(archive):
    """`photos.zip` -> `photos`, `data.tar.gz` -> `data` (the same rule the app
    uses for a batch extract)."""
    stem = os.path.splitext(os.path.basename(archive))[0]
    root, ext = os.path.splitext(stem)
    if ext.lower() == ".tar" and root:
        stem = root
    return stem or os.path.basename(archive)


def extract_folders(archives):
    """One folder next to each archive, numbered (`photos`, `photos_2`) when
    two archives of the selection would land in the same one."""
    taken = set()
    folders = []
    for archive in archives:
        parent = os.path.dirname(archive)
        stem = folder_name(archive)
        n = 1
        while True:
            name = stem if n == 1 else f"{stem}_{n}"
            path = os.path.join(parent, name)
            if path not in taken:
                taken.add(path)
                folders.append(path)
                break
            n += 1
    return folders


def group_by_parent(archives):
    """{folder: [archives in it]}, keeping the selection's order."""
    groups = {}
    for archive in archives:
        groups.setdefault(os.path.dirname(archive), []).append(archive)
    return groups


# --- The menu -------------------------------------------------------------------


class NanagoMenu(GObject.GObject, Nautilus.MenuProvider):
    def __init__(self):
        super().__init__()
        self._types = None

    def archive_types(self):
        if self._types is None:
            types = set()
            for app_id in APP_IDS:
                try:
                    info = Gio.DesktopAppInfo.new(app_id + ".desktop")
                except TypeError:
                    # PyGObject raises, rather than returning None, for a
                    # .desktop file that isn't installed (the other edition).
                    continue
                if info is not None:
                    types.update(info.get_supported_types() or [])
            self._types = tuple(types) or FALLBACK_TYPES
        return self._types

    def is_archive(self, info):
        if info.is_directory():
            return False
        mime = info.get_mime_type()
        return bool(mime) and any(Gio.content_type_is_a(mime, t) for t in self.archive_types())

    def get_file_items(self, *args):
        # Nautilus 43+ passes only the files; older versions pass the window first.
        files = args[-1]
        if not files:
            return []
        paths = []
        for info in files:
            if info.get_uri_scheme() != "file":
                return []
            path = info.get_location().get_path()
            if not path:
                return []
            paths.append(path)
        how = launcher()
        if how is None:
            return []

        top = Nautilus.MenuItem(name="NanagoMenu::Top", label="Nanago")
        submenu = Nautilus.Menu()
        top.set_submenu(submenu)

        compress = Nautilus.MenuItem(
            name="NanagoMenu::Compress",
            label=tr("Compress…"),
            tip=tr("Compress the selection with Nanago"),
        )
        compress.connect("activate", self.on_compress, how, paths)
        submenu.append_item(compress)

        if all(self.is_archive(info) for info in files):
            here = Nautilus.MenuItem(
                name="NanagoMenu::ExtractHere",
                label=tr("Extract Here"),
                tip=tr("Extract next to the archive"),
            )
            here.connect("activate", self.on_extract_here, how, paths)
            submenu.append_item(here)

            if len(paths) == 1:
                label = tr("Extract to “{}”").replace("{}", folder_name(paths[0]))
            else:
                label = tr("Extract Each to Its Own Folder")
            folder = Nautilus.MenuItem(
                name="NanagoMenu::ExtractToFolder",
                label=label,
                tip=tr("Extract into a folder named after the archive"),
            )
            folder.connect("activate", self.on_extract_to_folder, how, paths)
            submenu.append_item(folder)

        return [top]

    def get_background_items(self, *args):
        return []

    # One call per destination: Nanago takes a single --extract-to.
    def on_compress(self, _item, how, paths):
        run(build_argv(how, paths, add=True))

    def on_extract_here(self, _item, how, paths):
        for parent, archives in group_by_parent(paths).items():
            run(build_argv(how, archives, dest=parent))

    def on_extract_to_folder(self, _item, how, paths):
        for archive, folder in zip(paths, extract_folders(paths)):
            try:
                # The folder has to exist for the Flatpak to be handed it.
                os.makedirs(folder, exist_ok=True)
            except OSError as err:
                print(f"nanago_nautilus: couldn't create {folder}: {err}")
                continue
            run(build_argv(how, [archive], dest=folder))
