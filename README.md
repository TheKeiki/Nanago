<p align="center">
  <img src="docs/brand/banner-nanago.png" alt="Nanago extract tool" width="90%">
</p>

<div align="center">

[![Release](https://img.shields.io/badge/release-Nanago%201.0-green)](https://github.com/TheKeiki/Nanago/releases/tag/v1.0.0)
[![License](https://img.shields.io/badge/license-GPL%203.0-blue)](https://www.gnu.org/licenses/gpl-3.0.en.html)
[![Toolkit](https://img.shields.io/badge/toolkit-GTK4-orange)](https://www.gtk.org)

</div>

# Nanago

Nanago is an archiver extractor tool for GNOME with a 7-Zip-zstd front end familiar to Windows users, built using GTK4 and libadwaita.

Nanago is a **fork of [Septima](https://github.com/superuser-miguel/septima) by Miguel Almanzar**. It keeps Septima's engine and adds a more familiar UI to new and old Linux users, with some extras to make it easier to work with compressed files.

## Features

<h2 align="center">View and edit the archive without decompression!</h2>
<p align="center">
  <img src="docs/screenshots/screen-1.png" alt="Nanago main window with the toolbar buttons labelled" width="90%">
</p>
<p align="center">Button bar, file list with folder tree, preview pane and status bar.</p>
<p align="center">Add files to an existing archive, extract only the selection, clean <code>__MACOSX</code>, <code>.DS_Store</code>, <code>Thumbs.db</code>, <code>desktop.ini</code>.</p>
<p align="center">Interface in English and Spanish (menu → Language; restart to apply).</p>
<p align="center">Drag & Drop (Large and split files require holding down the mouse button for a few seconds before you can drop them; we're working on optimizing this, but in general, it's an issue with the GNOME + Wayland combo)</p>

***
<h2 align="center">Preview pane—view your files without extracting them!</h2>
<p align="center">
  <img src="docs/screenshots/screen-2.png" alt="Preview pane showing an image from inside an archive" width="90%">
</p>
<p align="center">Preview text (up to 1 MB) and images from inside the archive.</p>

***
<h2 align="center">Filename charset menu with autodetection</h2>
<p align="center">
  <img src="docs/screenshots/screen-3.png" alt="Filename charset menu with Shift-JIS, GBK, Big5 and Cyrillic options" width="90%">
</p>
<p align="center">Charset menu with autodetection (Shift-JIS, GBK, Big5, Cyrillic, …); extracted files get readable names.</p>

***
<h2 align="center">Support rar, zip, 7z encrypted archive format(7z, ZIP, RAR)</h2>
<p align="center">
  <img src="docs/screenshots/screen-4.png" alt="Password prompt for an encrypted archive" width="90%">
</p>
<p align="center">Password protected archives, batch encryption with a passwords file, checksums.</p>
<p align="center">Split archives open from any part</p>
<p align="center">Open <code>.001</code>, <code>.part1.rar</code>, <code>.r00</code> or <code>.z01</code> sets by picking any of their parts: Nanago finds the rest and opens the whole archive.</p>
<p align="center">In the Flatpak, Nanago asks for access to the folder that holds the parts.</p>

## Installation

Download the package for your system from the [latest release](https://github.com/TheKeiki/Nanago/releases/latest).

**Flatpak (any distribution)**
```
flatpak install --user Nanago-1.0.0.flatpak
```
The GNOME runtime comes from Flathub, so the Flathub remote must be enabled.

**Fedora (RPM)**
```
sudo dnf install ./nanago-1.0.0-1.fc44.x86_64.rpm
```
The RPM is built on Fedora 44. On other versions or distributions, use the Flatpak or build from source.

## Building from source

Nanago needs **GTK ≥ 4.19.4** and **libadwaita ≥ 1.8**. Check yours with
`pkg-config --modversion gtk4 libadwaita-1`. If your distribution is older
(Debian 13, Ubuntu 24.04, Linux Mint 22), use the Flatpak instead.

**1. Install the build dependencies**

Fedora:
```
sudo dnf install meson cargo rust gcc gcc-c++ make blueprint-compiler gettext \
  desktop-file-utils appstream gtk4-devel libadwaita-devel
```
Debian / Ubuntu:
```
sudo apt install meson cargo rustc gcc g++ make blueprint-compiler gettext \
  desktop-file-utils appstream libgtk-4-dev libadwaita-1-dev
```
Arch:
```
sudo pacman -S meson rust gcc make blueprint-compiler gettext \
  desktop-file-utils appstream gtk4 libadwaita
```

**2. Build and install Nanago**
```
git clone https://github.com/TheKeiki/Nanago.git && cd Nanago
meson setup builddir -Dprofile=default --prefix=$HOME/.local
meson install -C builddir
```
Make sure `~/.local/bin` is in your `PATH`.

**3. Provide 7zz**

Nanago uses 7-Zip ZS (`7zz`) for all archive work. Build it in a scratch folder:
```
cd "$(mktemp -d)"
curl -L https://github.com/mcmilk/7-Zip-zstd/archive/refs/tags/v26.05-v1.5.7-R1.tar.gz | tar xz
make -C 7-Zip-zstd-*/CPP/7zip/Bundles/Alone2 -f makefile.gcc
install -Dm755 7-Zip-zstd-*/CPP/7zip/Bundles/Alone2/_o/7zz ~/.local/libexec/nanago/7zz
```
Or use your distribution's `7zip` package (provides `7zz`; it lacks the extra
ZS codecs), or point to any binary with `NANAGO_7ZZ=/path/to/7zz`.

Run it with `nanago`. For debugging: `NANAGO_DEBUG=1 nanago`.

## Translations

`po/nanago.pot` is the template and `po/es.po` the Spanish catalog. To add a language, copy the template to `po/<lang>.po`, translate it, and add `<lang>` to `po/LINGUAS`.

## Credits and license

- Nanago © 2026 Keiki.
- Based on Septima © 2026 Miguel Almanzar.
- Archives are handled by the bundled [7-Zip ZS](https://github.com/mcmilk/7-Zip-zstd).

GPL-3.0-or-later. See `LICENSE`.
