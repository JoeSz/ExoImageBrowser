# ExoImageBrowser

[Magyar](README.hu.md)

Look through your photos, sort them into folders, throw away what you do not need. For Linux, Windows and macOS; works alone, or together
with the image viewer [ExoImageViewer](https://github.com/JoeSz/ExoImageViewer).

**This is an early version.** It never deletes anything without the trash unless you ask for it, and every move can be undone, but keep a
backup of photos that matter.

![The main window: folder tree, pictures, sidebar](docs/guide/pictures/main-en.webp)

**User guide:** [English](docs/guide/en.md) · [Magyar](docs/guide/hu.md) · [Deutsch](docs/guide/de.md)

| Search and filters | Pictures that are alike, turned copies too | Quick sorting |
|---|---|---|
| ![Searching with the filters](docs/guide/pictures/search-en.webp) | ![Pictures that are alike, in groups](docs/guide/pictures/alike-en.webp) | ![Quick sorting](docs/guide/pictures/sort-en.webp) |

## What it can do

- Folder tree with drives; pictures and whole folders can be dragged onto it, also from and into other programs
- Grid, masonry, filled rows or a list; the small pictures are made in the background, only what you see comes first
- JPEG, PNG, WebP, GIF, TIFF, HEIC, AVIF, JPEG XL, SVG, Photoshop, RAW; RAW + JPEG of the same picture as one
- **Videos** with a small picture and their length: from `ffmpeg` (or `ffmpegthumbnailer`, picture only) on Linux and macOS, from the system itself on Windows; without them they have a sign
- **Quick sorting** (Ctrl+F3): one picture large, a number key sends it to one of ten favourite folders, and the next one is there
- **Search** (Ctrl+F) in an index that is made in the background: words, tags, dates, places, cameras, stars (`year:2024 place:"Lake Balaton" -tag:cat`);
  file names also in folders without an index, and with a letter or two wrong; filters with numbers, and the descriptions of photo-describe if you use it
- **Title, description, tags, stars, day, place, author** (Ctrl+I), of one picture or of many at once, written into the files; undo brings the old ones back
- **Smaller JPEG and HEIC files** in their place: JPEG without loss, or both with a chosen quality (JPEG by a jpegli in Rust), tried side by side first; the originals go into the bin
- **Taking the extra data out** (camera, place, tags), also of HEIC, from the files or into clean copies, and **every field to edit**: EXIF, IPTC, XMP
- **New names from a pattern** (F2 with several selected) and **sorting into folders by date**, both with a preview
- **Descriptions by AI** for whole folders: title, description, tags, category, quality and readable text from a model on your computer (Ollama, LM Studio, Lemonade; if there is none, one question sets Ollama up with a model), with the time it will take, and translated into Hungarian or German by a dictionary that you can change; can be stopped and goes on later. Names of places come from the coordinates, with data that one button loads once from [GeoNames](https://www.geonames.org) (CC BY 4.0). The database is that of photo-describe
- **Similar pictures** (Ctrl+F5): the same file twice, smaller copies, turned ones, photos taken in one go, group by group with the best one first; you decide what goes
- **Skins**: other colours and icons from a folder or a zip file (Settings → Appearance), the same format as in ExoImageViewer. The usual icons are coloured ones in the style of Papirus, as in the viewer; sixteen skins come with the program (the licences of the icons lie beside them)
- **Compare** (F8) two to four pictures side by side with one zoom
- **Encrypted pictures** (`photo.jpg.age`): shown with a lock, and with their password as usual; decrypted only in the memory
- **Extensions** (Settings → Extensions): AI on this computer, AI in the internet (off until you switch it on, with your own key) and encrypted pictures are plugins that can be switched off one by one
- **Two panes** (Ctrl+F4): two folders side by side, F5 copies and F6 moves to the other one
- Copy, move, rename, trash, clipboard; a journal of the last 50 steps, Ctrl+Z takes them back
- Checks every copy to another disk before the original goes; asks when a name is taken, with both pictures side by side
- Marks (Q) that go along with the picture, rejects that go into the trash together
- Large preview (F3); double click opens the picture in the viewer, and Ctrl+Shift+B there leads back to it
- **Command line**: `--search` prints the pictures the index knows, `--open` shows them in the window, `--index-only` brings the index up to date (see below)
- English, German, Hungarian; light and dark

## Download

On the [releases page](https://github.com/JoeSz/ExoImageBrowser/releases/latest):

| System | File |
|---|---|
| Windows 10 / 11 | `exoimagebrowser-VERSION-windows-x86_64.zip` |
| Linux, with the Qt 6 of the system | `exoimagebrowser-VERSION-linux-x86_64.tar.gz` |
| Linux, everything in one file | `exoimagebrowser-VERSION-linux-x86_64.AppImage` |
| macOS (Apple / Intel) | `exoimagebrowser-VERSION-macos-arm64.zip` / `…-x86_64.zip` |

- **Linux:** needs glibc 2.41 or newer (Debian 13, Fedora 42, Ubuntu 25.04, Arch …); the `.tar.gz` also needs Qt 6 with its SVG part and libjpeg-turbo, the AppImage has them in it.
- **Start menu:** nothing is installed. Settings → General → "Integrate into the system" (or `--integrate`) puts the program into the start menu, on
  Linux also into "Open with" of folders, on Windows into their menu; the same button takes it out again. On Wayland the picture in the task
  bar comes from there, too. An AppImage that is replaced by a newer one in the same folder keeps its entry.
- **Windows, macOS:** the files are not signed. The system may ask at the first start; Windows with Smart App Control may refuse to start
  it. The macOS version is built automatically and nobody has tried it yet.

## Command line

```bash
exoimagebrowser --search dog year:2024 place:"Lake Balaton" -tag:sea   # as in the search field; every argument is a condition
exoimagebrowser --search dog --in ~/Pictures/2024 --limit 20           # only below this folder, at most 20
exoimagebrowser --search dog --open                                    # in the window; in the one that runs already, if there is one
exoimagebrowser --search dog --null | xargs -0 cp -t /tmp/dogs         # to another program: only the paths, all of them
exoimagebrowser --index-only                                           # goes through the watched folders and ends
exoimagebrowser --integrate                                            # into the start menu; --remove-integration takes it out
```

On a screen it shows at most 50 pictures with their descriptions (`--limit 0`: all). The exit code is 0 when something was found, 1 when
not, 2 after an error. On Windows `cmd` and PowerShell do not wait for a program with a window: `start /wait`, or `| more`.

## Building

The code that both programs share is in the project of the viewer, so the two folders have to lie beside each other:

```bash
git clone https://github.com/JoeSz/ExoImageViewer.git
git clone https://github.com/JoeSz/ExoImageBrowser.git
cd ExoImageBrowser
cargo build --release
```

Arch Linux needs `rustup base-devel clang cmake pkgconf qt6-base qt6-svg qt6-wayland libjpeg-turbo` and `QMAKE=/usr/bin/qmake6`. Debian,
Windows and macOS: see [.github/workflows/build.yml](.github/workflows/build.yml).

## Source

- `ui/*.slint`: the window; `ui/tr.slint`: texts used from Rust.
- `src/app/` connects the window with the rest; `src/dirs.rs` folders, `src/layout.rs` where the pictures lie, `src/pick.rs` the selection,
  `src/ops/` copying, moving, the trash and the journal, `src/thumbs/` the small pictures, `src/index/` searching.
- `lang/LANGUAGE/LC_MESSAGES/exoimagebrowser.po`: translations, written by `tools/lang.py`.

## License

GPL-3.0-or-later ([LICENSE](LICENSE)). The built program contains [zenjpeg](https://github.com/imazen/zenjpeg), which is under the AGPL-3.0; the two
licences allow that (section 13 of both), and the terms of the AGPL count for that part.
