# Nanago

An archive manager for GNOME. Open ZIP, RAR, 7z, TAR and more, browse them with a folder tree, preview text and images without extracting, and create new archives with modern codecs (Zstandard, Brotli, Fast-LZMA2…).

Nanago is a **fork of [Septima](https://github.com/superuser-miguel/septima) by Miguel Almanzar**. It keeps Septima's engine and adds a MacZip/WinRAR-style window, a filename charset menu and a Spanish translation.

## Features

- Button bar, file list with folder tree, preview pane and status bar.
- Preview text (up to 1 MB) and images from inside the archive.
- Filename charset menu with autodetection (Shift-JIS, GBK, Big5, Cyrillic, …); extracted files get readable names.
- Add files to an existing archive, extract only the selection, clean `__MACOSX`, `.DS_Store`, `Thumbs.db`, `desktop.ini`.
- Password protected archives, batch encryption with a passwords file, checksums.
- Interface in English and Spanish (menu → Language; restart to apply).

## Building

Requires GTK 4, libadwaita, Rust, Meson, `blueprint-compiler` and `gettext`.

```sh
meson setup builddir -Dprofile=development --prefix=$HOME/.local
meson install -C builddir
nanago
```

Debugging: `NANAGO_DEBUG=1 nanago`. To use another `7zz` binary: `NANAGO_7ZZ=/path/to/7zz`.

## Translations

`po/nanago.pot` is the template and `po/es.po` the Spanish catalog. To add a language, copy the template to `po/<lang>.po`, translate it, and add `<lang>` to `po/LINGUAS`.

## Credits and license

- Nanago © 2026 Keiki.
- Based on Septima © 2026 Miguel Almanzar.
- Archives are handled by the bundled [7-Zip ZS](https://github.com/mcmilk/7-Zip-zstd).

GPL-3.0-or-later. See `LICENSE`.
