# ExoImageBrowser: for developers

Languages: English · [Magyar](hu.md) · [Deutsch](de.md)

How the program is built, how to run and test it, and how to add something: a language, a skin, a plugin, or a change of the program itself.
What the program does for its users is in the [user guide](../guide/en.md).

| I want to … | Read |
|---|---|
| … change colours and icons | [Skins](#skins) (no programming) |
| … translate it into my language | [Texts and languages](#texts-and-languages) |
| … write a plugin | [A first plugin](#a-first-plugin) |
| … know how the plugins of the program work | [Plugins](#plugins) |
| … build it | [Building](#building), or step by step for each system: [Building it on a fresh system](building.en.md) |
| … find my way in the code | [The source code](code.en.md) |
| … change the program itself | [Changing the program](#changing-the-program) |
| … report a fault | [Faults and proposals](#faults-and-proposals) |

## The parts

The program is written in Rust, its windows in [Slint](https://slint.dev). Qt draws them on Linux, Slint itself on Windows and macOS. Reading picture files, small pictures and running plugins is the same code as in [ExoImageViewer](https://github.com/JoeSz/ExoImageViewer): the crate `exoimage-core`, which lies in the project of the viewer.

```mermaid
flowchart LR
    ui["ui/*.slint<br>the windows"] <--> app["src/app/<br>connects windows and work"]
    app --> work["src/<br>the work, without windows"]
    work --> core["exoimage-core (of the viewer)<br>picture files, data, plugin host"]
    work <-->|JSON lines and<br>shared memory| plugins["plugins/<br>programs of their own"]
    work <--> index[("index.db")]
```

| Folder | What is in it |
|---|---|
| `ui/` | the windows; `main.slint` is the main one, `theme.slint` has colours and icons, `tr.slint` the texts that are used from Rust. Letters are `Look.size`, `.small` or `.large`, never a number, and what has a text in it is multiplied by `Look.by`: the size can be set. Menus and short messages come from exocommon |
| `src/app/` | what happens when something is clicked: one file for each window or panel |
| `src/index/` | the index: collecting pictures in the background, the language of the search field (`query.rs`), pictures that are alike (`alike.rs`) |
| `src/ops/` | copying, moving, renaming, the bin, and the journal that takes all of it back |
| `src/thumbs/` | the stores of small pictures |
| `src/describing/` | descriptions by AI for whole folders: the run itself, translating, names of places, digiKam |
| `src/ai/` | the way to the plugins for AI |
| `src/` | everything else, one file for each subject: `dirs.rs` folders, `layout.rs` where the pictures lie, `pick.rs` the selection, `command.rs` the command line … The first lines of every file say what it is for. |
| `src/starter.rs`, `src/entry.rs` | Linux: the small program that is clicked. It loads the real one (`exoimagebrowser.app`, a library) and says in a window what is wrong if that fails. `entry.rs` is where the program itself begins |
| `plugins/` | the plugins that come with the program |
| `src/keeps.rs` | the two places for settings and data: every file of ours is named there, and only there. The work itself (moving, choosing, the page **Storage**) is done by exocommon |
| `lang/` | the translations. (The skins of all Exo programs lie in [exocommon](https://github.com/JoeSz/exocommon), in `skins/`.) |
| `docs/` | the user guide and these pages |
| `tools/` | the scripts that make the packages and the translations |

Every file, the types, the threads, and where to begin for a change: **[The source code](code.en.md)**.

### How the pictures get onto the screen

1. `src/dirs.rs` reads the folder, `src/layout.rs` says where each tile lies.
2. `src/thumbs/` gives the small picture: out of the memory, out of the store on the disk, or made anew by a few threads. What can be seen comes first. On Linux the store is the one that Dolphin and other programs use, too.
3. `src/app/grid.rs` keeps only the tiles that can be seen, so a folder with fifty thousand pictures is as quick as one with fifty.

**Nothing slow runs on the thread of the window.** Work goes to a thread of its own and sends its news (`News` in `src/app/work.rs`) back to the window.

### How files are moved

`src/ops/plan.rs` first says what would happen, and what stands in the way. `run.rs` does it, `journal.rs` writes down how to take it back. A copy to another disk is read again and compared before the original goes. Nothing is deleted without the bin unless the user has asked for it.

## Building

The short version for Arch Linux. Ubuntu, Fedora and the program for Windows, with times, sizes and the usual errors: **[Building it on a fresh system](building.en.md)**.

You need a current stable Rust ([rustup](https://rustup.rs)). On Linux also Qt 6 with its headers, a C++ compiler, clang, cmake, nasm and libjpeg-turbo. The three projects have to lie beside each other.

```bash
sudo pacman -Syu --needed base-devel git rustup clang cmake nasm pkgconf qt6-base qt6-svg qt6-wayland libjpeg-turbo
rustup default stable
git clone https://github.com/JoeSz/ExoImageViewer.git
git clone https://github.com/JoeSz/exocommon.git
git clone https://github.com/JoeSz/ExoImageBrowser.git
cd ExoImageBrowser
QMAKE=/usr/bin/qmake6 cargo build --release
bash tools/pack-linux.sh     # dist/linux/…tar.gz: the program with its plugins and skins, ready to run
```

Debian 13 and macOS: every step is in [.github/workflows/build.yml](../../.github/workflows/build.yml), with all packages by name. `VIEWER` and `COMMON` in that file are the states of ExoImageViewer and exocommon (the settings window and the skins of all Exo programs) that belong to this one. The program for Windows is also built on Linux, with `--target x86_64-pc-windows-gnu`.

A program that was only built, not packed, does not find its plugins: they belong into `plugins/NAME` beside it, each with its `plugin.toml`. `bash tools/pack-plugins.sh target/release FOLDER` puts them there.

## Testing

```bash
cargo build -p local-ai -p cloud-ai -p ollama-setup -p encrypted-pictures -p calendar -p map -p layered-pictures -p example-program -p example-library   # the tests start them
QT_QPA_PLATFORM=offscreen cargo test --workspace                            # all tests
cargo test --lib journal                                                    # only those with this word in their name
cargo fmt
```

- The tests stand at the end of the file they belong to; those that use the window like a user, with mouse and keys, are in `src/app/tests.rs`. They need no screen.
- Pictures for them are drawn while they run. Servers are imitated: no test needs the internet or a real model.
- `EXOIMAGEBROWSER_DATA=FOLDER` lets the program use other settings than your own, together with their index, plugins and skins. Use it whenever you try something out.

## Texts and languages

The text in the program is English: `@tr("Quick sorting")` in the `.slint` files. All translations stand in one place, `tools/lang.py`, one line for each text: English, Hungarian, German. This writes the files in `lang/` and says what is missing:

```bash
python tools/lang.py
```

**Correcting a text:** change its line there and run the script.

**A new language**, for example French:

1. Add a column to the lines in `tools/lang.py`, and its code where `("hu", "de")` stands. What is missing stays English.
2. Add the language to the list of names in `src/app/options.rs` (`spoken`), to `LANGUAGES` in `src/app/options.rs`, and its code to `language` in `src/app/mod.rs`.
3. The words of the search field (`year:`, `tag:` …) are in `src/index/query.rs`; the English ones always work.
4. The user guide: copy `docs/guide/en.md` to `fr.md` and translate it. This can come later.
5. The plugins say their names themselves: `names` and `labels` in each `plugin.toml`.

A button in German or Hungarian is easily twice as long as in English, so look at the windows once in your language.

## Skins

A skin is a folder or a zip file with colours and, if you like, icons. The format is the same in ExoImageViewer, ExoImageBrowser and ExoMotion, and one skin works in all of them: **[Making a skin](https://github.com/JoeSz/ExoImageViewer/blob/main/docs/skins.md)**.

The names of the 33 icons of this program are in `ICONS` in `src/app/skins.rs`, together with the names that the icon sets of Linux use for them (`ALSO`). The program's own ones are in `ui/icons/color`.

![The page of the skins](../guide/pictures/appearance-en.webp)

## Plugins

A plugin is a program of its own in a folder with a `plugin.toml`. The program starts it, writes an order into its input, one JSON object in each line, and reads the answers from its output. Large things such as pictures lie in memory that both see. The messages and the `plugin.toml` are the same as in the viewer: **[Writing a plugin](https://github.com/JoeSz/ExoImageViewer/blob/main/docs/plugins.md)**.

**What is different here:** the viewer puts the actions of every plugin into its menu. In ExoImageBrowser the actions of the plugins of others stand in the menu of a picture, under **Plugins**. Its own six are called at certain places instead:

| Plugin | Order | Where it is used |
|---|---|---|
| `local-ai`, `cloud-ai` | `models`: the list of models of a server | the window for descriptions, comparing models |
| | `ask`: a question, with a picture or without; the answer comes in pieces | describing, translating, comparing |
| `local-ai` | `ollama`: starts Ollama and holds it until the order is cancelled | whenever a model is needed |
| `cloud-ai` | `key`, `has-key`: the key of a service, in the password store of the system | the page of the plugins |
| `ollama-setup` | `set-up`, `load`, `remove`: Ollama and its models | the question in the window for descriptions and in the settings |
| `encrypted-pictures` | `open`: decrypts a file into shared memory; `seal`: encrypts what lies there with the same password | everywhere a picture is read or written (`src/sealed.rs`) |
| `layered-pictures` | `picture`: the finished picture of a Photoshop, Krita, OpenRaster or GIMP file, in shared memory | small pictures, preview, comparing, index |
| `calendar` | `days`: how many pictures each day or month has, and the best one | the calendar |
| `map` | `draw`: a map of any place and size, as a picture | the map |

The settings of each order and its answers stand at the beginning of its source: [`plugins/common/work.rs`](../../plugins/common/work.rs), [`plugins/ollama-setup/main.rs`](../../plugins/ollama-setup/main.rs), [`plugins/encrypted-pictures/main.rs`](../../plugins/encrypted-pictures/main.rs). For example, this is how the models of an Ollama are asked for:

```json
{"type":"run","action":"models","settings":{"server":"http://127.0.0.1:11434","kind":"ollama","farthest":"here"}}
```

And the answer:

```json
{"type":"data","data":[{"name":"qwen3.5:9b","sees":true,"cloud":""}]}
{"type":"done"}
```

![The page of the plugins](../guide/pictures/extensions-en.webp)

### A first plugin

A plugin can be written in any language. This one is in Python, for Linux and macOS, and says how large a picture is.

1. **Settings → Plugins → Plugins of others → Open folder.** Make a folder `picture-size` there.
2. Put a file `plugin.toml` into it:

   ```toml
   api = 2
   type = "program"
   name = "Picture size"
   version = "1.0.0"
   file = "picture-size"

   [[action]]
   id = "size"
   label = "Size of the picture"
   output = "text"
   ```

3. And beside it the program `picture-size`:

   ```python
   #!/usr/bin/env python3
   import json, sys

   def say(**message):
       print(json.dumps(message), flush=True)

   for line in sys.stdin:
       message = json.loads(line)
       if message["type"] == "run":
           million = message["width"] * message["height"] / 1_000_000
           say(type="text", text=f"{message['width']} x {message['height']}, {million:.1f} megapixels")
           say(type="done")
   ```

4. Open the settings again and switch it on. Then hold the right mouse button on a picture: **Plugins → Size of the picture**. With several pictures selected, the sizes of all of them stand in one window.

The folders [plugins/example-program](../../plugins/example-program) and [plugins/example-library](../../plugins/example-library) show more and can be taken as a beginning. Each is one source file with its `plugin.toml`:

| | `example-program` | `example-library` |
|---|---|---|
| What it is | a program of its own | a library that is loaded into the browser |
| If it crashes | only this action fails | the browser closes, too |
| **Black and white** | a picture comes back: it becomes a new file | the same |
| **Size and brightness** | a text comes back | the same |
| **Size of the file** | only the name of the file is needed (`input = "path"`) | – |
| **Ten seconds of nothing** | how something long is stopped | the same |

```bash
cargo build --release -p example-program      # target/release/example-program
rustc --edition 2021 -O --crate-type cdylib -o example-library.so plugins/example-library/main.rs
```

Build them in the folder of the project, and put each one with its `plugin.toml` into a folder of its own, like the one above. (The library is called `.dll` on Windows and `.dylib` on macOS; the program has `.exe` on Windows.)

Both also come with the program, with their source, in the folder `plugins` beside it, and stand on the page **Plugins**, switched off: to try them nothing has to be built. Below the name of a plugin stands the `label` of its first action; the examples have one for that which is in no menu (`output = "data"`). To change one, copy its folder under **another name** into your own folder of plugins. `the_examples_work` in `src/ops/action.rs` tests both of them.

Every message is described in [Writing a plugin](https://github.com/JoeSz/ExoImageViewer/blob/main/docs/plugins.md) of ExoImageViewer, and most plugins work in both programs. What is different here:

- A result with `output = "image"` becomes a new file beside the original, named after the `label`: `IMG_1 - Negative.jpg`.
- `input = "selection"` gets the whole picture: nothing can be selected inside of a picture here.
- Actions with `input = "marked"`, with `output = "data"` or with models (`needs`) are not in the menu.
- For several selected pictures the action is called once for each, one after the other.

**A new plugin of the program itself** needs its folder in `plugins/`, a line for it in the `[workspace]` of `Cargo.toml`, and its name in `src/plugins.rs`, where it also stands whether it is on without a word of the user. With `build = "../build.rs"` in its `Cargo.toml` Windows shows what the file is (name, version, license). The rule: what not everybody needs, or only seldom, is a plugin; what goes into the internet always is, and is off. (The map has a switch of its own for that: only the squares of OpenStreetMap are loaded, and only when the user has switched them on.)

**The simple map** is `plugins/map/world.map`, made by [`tools/map-data.py`](../../tools/map-data.py) from the data of [Natural Earth](https://www.naturalearthdata.com) (public domain). Another server for the squares can be set in `settings.json` as `map_tiles`; look at its terms of use first.

`cloud-ai` is the only part of the program that can send a picture into the internet, and `local-ai` refuses every address outside of the own network.

## Changing the program

- **One subject, one file.** The work does not know the windows (`src/`), the windows do not do the work (`src/app/`, `ui/`). So most things can be tested without a window.
- **Comments say why**, in English and in plain words. The code says what.
- **No new dependency without need.** Every line in `Cargo.toml` says what it is for.
- **What the user has must not get lost.** Every change of files can be undone or goes through the bin, and nothing that was written by hand is overwritten by a model.
- **Pictures stay on the computer.** Nothing goes into the internet unless the user has switched it on, and what is encrypted never comes to the disk unencrypted. Changes that would alter this are not taken.
- A change of the shared code belongs into ExoImageViewer first.

## Releases

The version stands in `Cargo.toml`. A tag with the same number (`v0.21.0`) starts the build on GitHub: tests, then the packages for Linux, Windows and macOS, and at the end the release with their checksums. If GitHub has no free Mac, the release comes without that package.

## Faults and proposals

Please write to the [issues](https://github.com/JoeSz/ExoImageBrowser/issues): what you did, what you expected, and what happened instead. **F1** says the version. If one certain file makes trouble, it helps most to have it; look first whether there is something private in it.

For a larger change, please ask there first, before you put work into it. The licence is GPL-3.0-or-later; what you contribute comes under the same one.
