# Changelog

What changed in each release of Nanago, newest first. Nanago is a fork of
[Septima](https://github.com/superuser-miguel/septima) by Miguel Almanzar; the
entries up to 0.7.0 are Septima's own history. The same notes, in shorter
form, are in the app's About window.

## 1.1.0 — 2026-12-29

A right-click menu in Files, a Type column, sortable columns and a floating
progress window.

- **Right-click menu in Files** — Added a nautilus-python extension for a *Nanago* submenu with *Compress…*, *Extract Here* and *Extract to "name"* (or *Extract Each to Its Own Folder* for several). In the Flatpak, Added a pop-up window that appears when the program is first launched, it shows the manual steps to add the extension and menu since Flatpaks have permission and access restrictions outside their sandbox.
- **Floating window for extraction from the Files/Nautilus Menu** — only a small progress
  window shows, and Nanago quits when it is done. If something fails or needs
  a password, the main window opens to say so. Files that already exist are
  kept and the new ones are renamed.
- **Command line** — `nanago --add FILE…` opens New Archive with those files
  and folders in it; `nanago --extract-to DIR FILE…` extracts the archives into
  `DIR` without asking. `--help` lists them.
- **Open a file on double click** — double-click opens a file without extraction with its default
  app or the *Open With* window when there is none. Anything that looks like a
  program or a script asks first.
- **New 'Type' column** — replaces the Method column
- **Sortable columns** — click a header to sort by Name, Type, Size, Date or
  CRC.
- **One progress window** — jobs show in a floating window with a single
  *Cancel* button that stops the whole batch, instead of the bottom panel.
- **Fixes** — resizing columns, and when files can't be read, the error lists
  which ones.
- **Spanish translations for new items**

## 1.0.0 — 2026-12-16

Split archives, instant drag and drop, and the first RPM and Flatpak packages.

- **Split archives** — they open from any part (`.001`, `.part1.rar`, `.r00`,
  `.z01`), and Nanago says which part is missing. In the Flatpak it asks for
  access to the folder that holds the parts.
- **Drag and drop** — dragging files out of Nanago starts instantly and
  extracts on drop, folders and large files included, with a notice while it
  works.
- **Packages** — RPM for Fedora and a Flatpak for any distribution.

## 0.9.2 — 2026-12-16

A simpler icon and a tidier status bar.

- **New icon** — a simpler purple folder with a zipper, replacing the green one.
- **Status bar** — the archive summary and the selection are centred.
- **Spanish** — corrections to the Spanish translation.

## 0.9.1 — 2026-12-13

A new icon, and tidier wording.

- **New icon** — Nanago has its own icon, and the start page shows it.
- **Spanish** — corrections to the Spanish translation.
- **Legal section** — credits Septima and its author as the base project.

## 0.9.0 — 2026-12-12

Archives with encrypted file names open without the password.

- **Locked and empty instead of not opening** — a 7z whose file names are
  encrypted can't be listed without its password. Cancelling the password
  prompt used to leave the archive unopened; now it opens empty and locked,
  with a banner and an *Unlock* button, like a RAR with encrypted files. Add,
  extract, test, rename and delete stay off until it is unlocked.
- **A wrong password says so** — when the file names are encrypted, a wrong
  password now shows "That password didn't work" before asking again.

## 0.8.0 — 2026-12-12

First release of Nanago, a fork of Septima 0.7.0.

- **New name and identity** — the app is Nanago, with ID
  `io.github.TheKeiki.Nanago`, the `nanago` binary and `NANAGO_*` environment
  variables. The About window credits Keiki and Miguel Almanzar (Septima),
  and 7-Zip ZS.
- **A new window** — a button bar (Open, New | Add, Extract, Extract All,
  Delete, Clean | preview), a file list with a folder tree, a preview pane and
  a status bar with archive size, file and folder counts and the selection.
- **Preview** — text files up to 1 MB and images are shown from inside the
  archive without extracting everything; encrypted archives show a locked
  state with an *Unlock* button.
- **Filename charset menu** — entry names are read as raw bytes and decoded
  with the charset you pick, or autodetected (UTF-8, Shift-JIS, Windows-1252,
  then Latin-1). Shift-JIS, EUC-JP, GBK, Big5, CP949, Cyrillic, Greek,
  Turkish, Hebrew, Arabic, Baltic, Thai, Vietnamese and Western sets are
  offered. Extracted files and dragged-out entries get readable names.
- **Password-protected archives ask first** — an encrypted ZIP or RAR asks
  for the password as soon as you open it, and checks it against the smallest
  encrypted file without extracting anything. A wrong password asks again.
  Cancel still opens the archive locked: the file names are browsable, a
  banner offers *Unlock*, and previews, extraction and drag-out wait for the
  password.
- **Add, extract the selection, clean** — add files and folders to an
  existing archive, extract only what is selected, and remove `__MACOSX`,
  `.DS_Store`, `._` files, `Thumbs.db` and `desktop.ini`. Rename and delete
  are off for read-only formats such as RAR.
- **Languages** — *Language* in the menu switches between English and Spanish
  (Mexico); the choice is saved and applied after a restart. Help text that
  comes from the engine stays in English.

## 0.7.0 — 2026-11-24

Big batches, and more ciphers.

- **A cap on how many archives run at once** — a batch used to start one
      `7zz` per archive, all together, so a hundred archives meant a hundred
      processes. Now half as many as the CPU has threads run (at least 2, at
      most 8) and the rest wait. Creating archives runs fewer side by side
      when each one already uses every thread or a large share of free memory.
- **A job list that copes** — a running/waiting count, *Cancel All*,
      scrolling after five rows, and waiting archives that can be cancelled
      before they start. A long list of failures scrolls inside its dialog.
- **Batch extract has its own way in** — *Extract Several Archives* in the
      menu, on the start page and on Ctrl+Shift+E; opening several archives
      from Files offers it too.
- **Four more encryption methods for 7z** — XChaCha20-Poly1305 and the
      three AES/XChaCha20 cascades from
      [mcmilk/7-Zip-zstd#505](https://github.com/mcmilk/7-Zip-zstd/pull/505),
      each offered only when the `7zz` in use has it, and labelled with where
      it opens (7-Zip ZS 26.05 or newer, not stock 7-Zip). None is ranked
      above another, and AES-256 stays the default.
- **Presets don't downgrade quietly** — a preset whose encryption method
      isn't available says so instead of switching to AES-256 without a word.
- **Passwords file: a clearer folder prompt** — the sandbox lets Septima
      read the passwords file you open but not its neighbours, so it asks for
      the folder; the prompt now says why and opens in the right place.

## 0.6.0 — 2026-11-20

Keyboard, help, and no silent overwrites.

- **Extracting never replaces a file without asking** — before 0.6, an
      extract into a folder that already held a file of the same name replaced
      it silently. Septima now checks first and, only on a clash, asks: *Keep
      both* (default), *Skip* or *Replace*. Batch extract asks when an
      archive's folder already exists. *Skip* can't be combined with deleting
      the archive afterwards, since the skipped files would go with it.
- **Keyboard shortcuts** throughout, listed on Ctrl+?. Delete and F2 act on
      the file list only, so they still work inside text fields.
- **What Septima Can Do** (F1), generated from the code and kept honest by
      a test.
- **About window** with release notes and the bundled 7-Zip ZS build.

## 0.5.2 — 2026-11-19

- Bundles 7-Zip ZS 26.05 (v1.5.7, Release 1), which fixes a buffer overflow in
  the brotli decoder (CVE-2026-111497) and a use-after-free when extracting
  standalone `.zst`, `.br`, `.lz4`, `.lz5` and `.liz` files. Truncated or
  corrupt archives now report an error instead of extracting silently.

## 0.5.1 — 2026-09-28

Batches that finish quietly.

- **One notice per batch, not one per archive** — a batch of 50 used to
      queue 50 notices (100 with checksum files on), still scrolling past long
      after the work was done. Now a batch ends with one summary — *"Extracted
      48 archives · 2 failed"* — with a Show in Files button.
- **Failures collected, not interrupting** — one dialog at the end lists
      what failed and why, instead of an error pop-up per archive mid-run.
- **One password question for a batch extract** — encrypted archives in a
      batch are held until the rest finish, then Septima asks once for all of
      them (a wrong password asks again; Cancel skips them).
- **No password box by default** — the batch-extract dialog hides the
      password field behind a "These archives are password-protected" switch,
      so a batch of ordinary archives no longer looks like it wants one.
- **Same-name items no longer collide** — `photos.zip` + `photos.7z` in one
      batch extract to `photos/` and `photos_2/` instead of overwriting each
      other; `report.txt` + `report.pdf` compress to `report.7z` and
      `report_2.7z` instead of two jobs writing one file.

## 0.5.0 — 2026-08-16

Batch encryption with a portable passwords file.

The headline feature: encrypt *a pile of things* without inventing a password
per item or reusing one across all of them.

- **Unique password per archive** — in batch mode ("create a separate
      archive for each item"), every archive gets its own 64-character password
      drawn from the kernel CSPRNG, and the set is recorded in a **passwords
      file** you save where you like.
- **The passwords file is just a file** — readable JSON with one entry per
      archive: name, what it was made from, the password, its SHA-256, when it
      was written, and the cipher in plain words ("7z, AES-256, encrypted
      headers") — the thing nobody remembers six months later. Keep it in
      KeePassXC, Bitwarden, `pass`, a vault, or a drawer. Septima never talks to
      a password manager's API, so every one of them works by default.
- **Optional password protection for the file itself** — standard symmetric
      OpenPGP via the runtime's `gpg -c`: no keys, no keyring, no host access,
      and any `gpg` anywhere opens it. Chosen **before** the run, so a protected
      run never leaves a plaintext moment on disk; declining shows a plain-words
      warning instead of silently writing secrets next to the archives.
- **Crash-safe ordering** — all passwords are written atomically *before*
      the first archive is created, and the file is rewritten (temp + rename)
      after each archive completes. No archive can exist whose password doesn't.
- **The other half: batch decrypt** — open a passwords file with the Open
      button, by dropping it in, or from the command line, and Septima offers to
      extract every archive it lists with its recorded password. A per-entry
      picker with select-all/clear (and a filter past ten rows) means you can
      take just the two you need; missing archives and empty passwords are
      skipped loudly, and only basenames are trusted, so a hand-edited
      `../evil` can't walk out of the folder.
- **Drag-out to extract** — the missing half of drag and drop: select
      entries in an open archive, drag them into Files, and they arrive
      extracted. Directories bring their subtree.
- Presets now capture the encryption method, the checksum-file switch and
      the batch password choices, instead of dropping them.

## 0.1.0 to 0.4.0 — July and August 2026

Everything the first four releases added, as one list.

- **Browse & extract** — any archive `7zz` reads, with live progress, cancel
      and password support.
- **Create with full tuning** — format × codec × level, dictionary, solid,
      threads, live memory estimate, BCJ, volumes, encryption, advanced switches.
- **Transparent nested browse + extract** — open, browse and extract a
      `.tar.zst` / `.tgz` / `.tar.xz` in one gesture, both ways.
- **Named compression presets** — save and reuse tuning profiles.
- **Staged input list** — Add Files / Add Folder across locations, per-item
      remove, and drag-and-drop from the file manager.
- **Drop-to-open** — drag an archive onto the window to open it.
- **Hash calculator** — CRC-32, SHA-256/512, SHA3-256, BLAKE3, xxHash, with
      copy and verify-against-a-checksum.
- **Honest progress on big jobs** — an indeterminate "Scanning…" state while
      `7zz` enumerates the input, so a large selection no longer sits at 0%
      looking frozen.
- **Selection totals** — the staged file count and total size are measured in
      the background and shown under Files, with a nudge when a selection is big
      enough to take a while.
- **Responsive cancel** — Cancel takes effect in well under a second even
      while `7zz` is silent, and the half-written archive is deleted rather than
      left behind looking complete.
- **Self-hosted Flatpak repo** — a signed OSTree repo + `.flatpakref` so
      `flatpak update` pulls new releases directly, no re-download needed.
- **Post-extract actions** — a "Show in Files" action and an optional
      "delete the archive afterwards" toggle, including split-volume archives.
- **Generate a checksum file** — optionally write a `.sha256` file next to
      a newly created archive (one line per volume part, for split archives).
- **In-archive edit** — delete / rename entries (multi-select for delete),
      plus a "Test Archive" action with the same live progress as extract.
- **Batch extract** — select or drop several archives at once and each
      extracts into its own new folder next to itself, no per-archive prompts.
- **Batch compress** — stage several files/folders, flip "Create a separate
      archive for each item," and each one is compressed into its own archive
      saved next to it, instead of combining them into one.

Full `7zz` CLI parity, completed in **v0.4.0** — genuine 1:1 coverage of what
the bundled `7zz` can create on Linux:

- **Complete hash calculator** — CRC-64, MD5, SHA-1, SHA-384, SHA3-512 and
      BLAKE2sp added, and xxHash split into XXH32 / XXH64 (13 digests in all).
      _(v0.3.0)_
- **Zip encryption method** — choose AES-256 for zip instead of the weak
      ZipCrypto default. _(v0.3.0)_
- **More format × codec combinations** — **XZ** and **Deflate64** inside
      zip, and **Brotli / LZ4 / LZ5 / Lizard** as `tar` post-compressors.
      _(v0.3.0)_
- **Architecture / filter picker** — a real control for the filter family:
      Delta, ARM64, ARM/ARMT, PPC, SPARC, RISC-V and BCJ2, alongside x86 BCJ.
- **Lizard family × level picker** — surface the four method families
      (fastLZ4 / LIZv1, ± Huffman) instead of one flat 10–49 slider.
- **Standalone single-stream creation** — write a raw `.zst` / `.br` /
      `.lz4` / `.lz5` / `.xz` / `.gz` / `.bz2` stream, not only `tar` + a
      compressor.

**v0.4.0 also repairs Brotli creation.** Every `.br` and `.tar.br` written by
v0.3.0 was corrupt — it failed its own integrity test — because Septima always
passed `-mmt`, and that flag silently switches `7zz` between two incompatible
brotli stream formats. Fixed on the write *and* read side; existing broken files
can't be repaired, so recreate them. Also reported upstream
([#352](https://github.com/mcmilk/7-Zip-zstd/pull/352#issuecomment-5144178288),
and the detection design in
[#538](https://github.com/mcmilk/7-Zip-zstd/issues/538)) — see
[the write-up](https://superuser-miguel.github.io/septima/blog/2026-07-27-brotli-mmt-corruption.html).
`.tar.br` / `.tar.lz5` / `.tar.liz` are transparently browsable again too.
