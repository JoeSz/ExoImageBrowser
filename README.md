# ExoImageBrowser

English · [Magyar](README.hu.md) · [Deutsch](README.de.md)

![The main window: folder tree, pictures, sidebar](docs/guide/pictures/main-en.webp)

Look through your photos, sort them into folders, find them again, throw away what you do not need. For Linux, Windows and macOS, without installing
anything. Works alone, or together with the image viewer [ExoImageViewer](https://github.com/JoeSz/ExoImageViewer).

### [📖 User guide](docs/guide/en.md) · [🛠 For developers](docs/developer/en.md) · [🔨 Building it](docs/developer/building.en.md) · [⬇ Download](#download)

- **Quick.** Written in Rust, without a browser inside. The small pictures are made in the background, and what you see comes first.
- **Careful.** Nothing is deleted without the bin unless you ask for it, **Ctrl+Z** takes back the last 50 steps, and a copy is checked before the original goes.
- **Finds things.** By words, tags, date, place, camera and stars, also with a letter or two wrong. And pictures that are alike, turned copies too.
- **Private.** The AI runs on your own computer. Nothing goes into the internet unless you switch it on.
- **Free and open source.** GPL-3.0, no advertising, no account, no data collection. English, German and Hungarian.

**This is an early version.** Keep a backup of photos that matter.

## What it looks like

| One key sends a picture to its folder | Pictures that are alike, the best one first |
|---|---|
| ![Quick sorting](docs/guide/pictures/sort-en.webp) | ![Pictures that are alike, in groups](docs/guide/pictures/alike-en.webp) |
| **Searching, with filters and numbers** | **Comparing with one zoom** |
| ![Searching with the filters](docs/guide/pictures/search-en.webp) | ![Two pictures side by side](docs/guide/pictures/compare-en.webp) |
| **Descriptions by a model on your computer** | **Seventeen skins** |
| ![The window for descriptions by AI](docs/guide/pictures/ai-en.webp) | ![The page of the skins](docs/guide/pictures/appearance-en.webp) |

## What it can do

The headings lead to the detailed description in the [user guide](docs/guide/en.md).

| | |
|---|---|
| **[Looking through](docs/guide/en.md#the-window)** | Folder tree with drives; grid, columns, filled rows or a list; large preview; JPEG, PNG, WebP, GIF, TIFF, HEIC, AVIF, JPEG XL, SVG, Photoshop, Krita, OpenRaster, GIMP, RAW (with its JPEG as one picture), videos with their length |
| **[Moving](docs/guide/en.md#moving-pictures-by-dragging)** | Drag pictures and whole folders, also from and into other programs; [two folders side by side](docs/guide/en.md#two-folders-side-by-side); a journal that takes everything back |
| **[Quick sorting](docs/guide/en.md#quick-sorting)** | One picture large, one key for each of ten favourite folders, and the next one is there |
| **[Search and filters](docs/guide/en.md#search-and-filters)** | `year:2024 place:"Lake Balaton" -tag:cat`, or the same with a click; an index that is made in the background |
| **[Pictures that are alike](docs/guide/en.md#pictures-that-are-alike-and-comparing)** | The same file twice, smaller and turned copies, photos taken in one go; two to four pictures side by side |
| **[Calendar](docs/guide/en.md#calendar)** and **[map](docs/guide/en.md#map)** | When and where the pictures were taken; the map works without the internet, OpenStreetMap can be switched on |
| **[Title, tags, day, place](docs/guide/en.md#title-tags-day-place)** | Written into the file, for one picture or many at once; every field of EXIF, IPTC and XMP; names from a pattern, folders by date |
| **[Smaller files, no extra data](docs/guide/en.md#smaller-files-and-no-extra-data)** | JPEG without loss, JPEG and HEIC with a chosen quality; the place or everything taken out, also into clean copies |
| **[Descriptions by AI](docs/guide/en.md#descriptions-by-ai)** | Title, description, tags and readable text for whole folders, translated into Hungarian or German; with Ollama, LM Studio or Lemonade |
| **[Encrypted pictures](docs/guide/en.md#encrypted-pictures)** | `photo.jpg.age` behind a lock; opened with its password it is a picture like all others, decrypted only in the memory |
| **[Plugins](docs/guide/en.md#plugins)** | What not everybody needs can be switched off, one by one |
| **[Appearance](docs/guide/en.md#appearance)** and **[settings](docs/guide/en.md#the-settings-page-by-page)** | Light, dark, skins; everything else page by page |
| **[Command line](docs/guide/en.md#command-line)** | Searching without the window, for scripts and timers |

## Download

On the [releases page](https://github.com/JoeSz/ExoImageBrowser/releases/latest):

| System | File |
|---|---|
| Windows 10 / 11 | `exoimagebrowser-VERSION-windows-x86_64.zip` |
| Linux, with the Qt 6 of the system | `exoimagebrowser-VERSION-linux-x86_64.tar.gz` |
| Linux, everything in one file | `exoimagebrowser-VERSION-linux-x86_64.AppImage` |
| macOS (Apple / Intel) | `exoimagebrowser-VERSION-macos-arm64.zip` / `…-x86_64.zip` |

Unpack it and start it. Take the folder `plugins` along if you move the program, and on Linux the file `exoimagebrowser.app`: the small `exoimagebrowser` beside it only starts it, and says in a window what is missing if it cannot.

- **Linux:** needs glibc 2.41 or newer (Debian 13, Fedora 42, Ubuntu 25.04, Arch …); the `.tar.gz` also needs Qt 6 with its SVG part and libjpeg-turbo, the AppImage has them in it.
- **Start menu:** Settings → General → "Integrate into the system" puts the program there and takes it out again. An AppImage that is replaced by a newer one in the same folder keeps its entry.
- **Windows, macOS:** the files are not signed. The system may ask at the first start; Windows with Smart App Control may refuse to start it. The macOS version is built automatically and nobody has tried it yet.

## License

GPL-3.0-or-later ([LICENSE](LICENSE)). The built program contains [zenjpeg](https://github.com/imazen/zenjpeg), which is under the AGPL-3.0; the two
licences allow that (section 13 of both), and the terms of the AGPL count for that part. Names of places come from [GeoNames](https://www.geonames.org)
(CC BY 4.0), the simple map from [Natural Earth](https://www.naturalearthdata.com) (public domain), and the one from the internet, when it is switched on, from
[OpenStreetMap](https://www.openstreetmap.org/copyright) (© OpenStreetMap contributors, ODbL). The licences of the icons lie beside the skins.
