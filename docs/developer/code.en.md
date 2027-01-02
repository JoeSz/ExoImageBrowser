# The source code

Languages: English · [Magyar](code.hu.md) · [Deutsch](code.de.md)

For somebody who opens this code for the first time: what lies where, what happens between the start and the pictures on the screen, who owns what, and where to begin for a change. How to build it is in [Building it on a fresh system](building.en.md), the rules for changes are in [For developers](en.md#changing-the-program).

**Contents:** [In five minutes](#in-five-minutes) · [From the start to the pictures](#from-the-start-to-the-pictures) · [The main types](#the-main-types) · [The threads](#the-threads) · [Where to begin](#where-to-begin) · [Every file](#every-file)

## In five minutes

- **Three layers.** `ui/` draws. `src/app/` connects: it takes what the mouse and the keys do and puts results into the window. Everything else in `src/` does the work and knows no window.
- **One thread for the window.** Nothing slow runs on it. Work goes to other threads, which send a `News` back.
- **Everything goes by path.** A picture is the path of its file. There is no library into which pictures have to be imported, and the index can be thrown away at any time.
- **What changes files is a `Job`.** One thread does them one after the other, and each one leaves the steps that take it back.
- **Two other projects are built in:** `exoimage-core` (reading and writing picture files, running plugins) from [ExoImageViewer](https://github.com/JoeSz/ExoImageViewer), and [exocommon](https://github.com/JoeSz/exocommon) (settings window, skins, menus, icon beside the clock, the places of the files).

Good files to read first, in this order: `src/layout.rs` (only numbers, easy to follow), `src/app/folders.rs`, `src/app/grid.rs`, the beginning of `src/app/work.rs`, and then `take_news` in `src/app/mod.rs`, where everything comes together.

## From the start to the pictures

```mermaid
sequenceDiagram
    participant W as thread of the window
    participant B as in the background
    W->>W: starter.rs → entry.rs → app::run
    W->>B: open_folder → work::read_folder
    B-->>W: News::Listed (files, first sizes)
    W->>W: take_files → layout::arrange → Grid::show
    W->>B: Loader: these can be seen
    B-->>W: News::Thumbs (some are ready)
    W->>W: Grid::show puts them into the tiles
```

1. **The file that is started.** On Linux `src/main.rs` calls `src/starter.rs`. It loads the real program, the library `exoimagebrowser.app`, and says in a window of its own what is missing if that fails. On Windows and macOS `main.rs` goes straight on.
2. **`src/entry.rs`** reads the command line with `start::parse`. `--search`, `--index-only` and the like are done by `src/command.rs` without a window. If a window of the program is there already, `src/handover.rs` may send the wish to it, and this start ends.
3. **`app::run`** in `src/app/mod.rs` opens the places of settings and data (`src/keeps.rs`), makes the window and the `App`, and runs the loop of Slint until the window is closed.
4. **`App::new`** reads the settings, starts the threads, connects every callback of the window (`connect`), and opens the last folder.
5. **`open_folder`** in `src/app/folders.rs` gives the folder a new number (`round`), empties the grid and has the folder read by `work::read_folder`. The answer comes as `News::Listed`, with the width and height of the first pictures, so that nothing jumps. The others follow as `News::Pixels`. An answer with an old number is thrown away: the user has gone on.
6. **`take_files`** gives the files to the `Grid`. It sorts them, and `layout::arrange` works out where each tile lies, from the width and height of every picture. These are only numbers; nothing is drawn yet.
7. **`App::show`** calls `Grid::show` with the part of the grid that can be seen. Only for these pictures there are tiles in the window, and a tile that scrolls out is used again for the next picture.
8. **The small pictures.** `Grid::show` tells the `Loader` (`src/thumbs/mod.rs`) what can be seen. Its threads take these first, then the nearest ones, then the rest of the folder: out of the store on the disk, or made by `decode::thumbnail`. `News::Thumbs` says only that something is ready. `take_news` calls `show` once more, and the tiles take their pictures.

Scrolling begins at step 7, another size of the pictures at 6, a search at 6 with files from the index instead of a folder.

## The main types

| Type | Where | What it is, and who owns it |
|---|---|---|
| `MainWindow` | `ui/main.slint` | the window. Slint makes the Rust type out of it; properties are set, callbacks come back |
| `App` | `src/app/mod.rs` | the program behind the window, one for each. It is held by `app::run` in an `Rc`; callbacks and timers know it only weakly, so it goes when the window goes |
| `State` | `src/app/mod.rs` | everything that changes: settings, folder, grid, tree, search, open dialogs. It lies in `App::st`, a `RefCell`: borrow it shortly, and never while you call something that borrows it, too |
| `Pane` | `src/app/panes.rs` | what the other one of two folders side by side has for itself. All code works on the active pane; `with_other` lets the two change places for a moment |
| `Grid` | `src/app/grid.rs` | the files of a folder in their order, their places, the selection, and the tiles that can be seen |
| `Arranged`, `Shape` | `src/layout.rs` | where each tile lies; what is at this point; which one is to the right of it |
| `Pick` | `src/pick.rs` | the selection: numbers of places in the grid, and the current picture |
| `Entry`, `Listing`, `Tree` | `src/dirs.rs` | a file with size and date; a folder that was read; the tree on the left |
| `Loader`, `Cache` | `src/thumbs/mod.rs` | the small pictures of a pane, with threads of its own; the store on the disk behind it |
| `News`, `Tell` | `src/app/work.rs` | what the background says to the window, and the way there. `Tell` can be copied into every thread |
| `Job`, `Outcome` | `src/app/work.rs`, `src/ops/run.rs` | something to do with files, and how it went: what was done, what was left out and why |
| `Entry`, `Back`, `Journal` | `src/ops/journal.rs` | a step in the list of what was done; how each file goes back; the list itself |
| `Index` | `src/index/mod.rs` | the SQLite file of the index. The keeper and the finder (see below) each open it for themselves |
| `Plugin`, `Answer` | exoimage-core, through `src/plugins.rs` | a plugin that was found; what it has answered |
| `Settings` | `src/settings.rs` | `settings.json` |
| `Storage` | exocommon, through `src/keeps.rs` | where our files lie. Ask it for a path, never build one yourself |

## The threads

The window owns its state alone; the others get copies and send news. The few locks lie in `src/thumbs/mod.rs`, `src/plugins.rs`, `src/layers.rs`, `src/sealed.rs`, `src/video.rs` and `src/ai/ollama.rs`, and around the journal.

| Thread | Where | What it does |
|---|---|---|
| the window | `src/app/` | everything that is seen |
| small pictures, 2 to 6 for each `Loader` | `src/thumbs/mod.rs` | one `Loader` for the left pane, one for the right one, one for the calendar and the map; the threads sleep until there is something to do |
| worker | `worker` in `src/app/work.rs` | does every `Job`, one after the other |
| keeper of the index | `src/index/keeper.rs` | goes through the watched folders with a low priority; waits while files are copied |
| finder | `finder` in `src/app/search.rs` | searches in the index, and counts for the filters |
| about | `about` in `src/app/work.rs` | reads what the sidebar shows; only the last picture counts |
| large pictures | `large_pictures` in `src/app/work.rs` | preview and comparing |
| counter | `counter` in `src/app/work.rs` | the numbers beside the folders of the tree |
| listener | `src/handover.rs` | takes wishes of a program that was started later |
| short ones | `thread::spawn` where it is needed | one question, one answer: a folder, a dialog of the system, a version number |

Two patterns come again and again. **"Only the last one counts":** a thread takes all waiting orders out of its channel and does only the last one. **"Still wanted?":** an answer carries the number of its question (`round`, `asked`), and `take_news` leaves out what nobody waits for any more.

## Where to begin

| You want to … | Begin here |
|---|---|
| … add an entry to the menu of a picture | `MenuItem` in `ui/main.slint` with `root.act("my-word")`, then a line for `"my-word"` in `act` in `src/app/actions.rs` |
| … add a key | `key` in `src/app/actions.rs`; the preview, comparing and quick sorting have their own function for keys |
| … add a setting | a field with its usual value in `src/settings.rs`, its line in `list_all` and in `take` in `src/app/options.rs`, its text in `ui/settings_texts.slint`; what has to happen at once stands in `settings_changed` |
| … do something new with files | a function in `src/ops/` that returns an `Outcome` with the way back; a `Job` in `src/app/work.rs`; what is said about it in `job_done` in `src/app/actions.rs` |
| … show something new about a picture | `About` in `src/app/work.rs` reads it in the background, `src/app/side.rs` makes lines of it, `ui/side.slint` shows them |
| … add a field to the search | `Field` in `src/index/query.rs` with its names, then what it means in `src/index/mod.rs` |
| … keep something new about each picture in the index | `src/index/details.rs` reads it, the table stands in `src/index/mod.rs`. With another `VERSION` the index is made anew |
| … show another sort of files | usually in `exoimage-core`, or as a plugin with a `[pictures]` part; `src/decode.rs` says what the browser shows |
| … change how the pictures lie | `src/layout.rs`, with its tests |
| … add a window | a `.slint` file of its own, and a file of the same name in `src/app/`; `said.slint` with `foreign.rs` is the smallest one |
| … add something that not everybody needs | [a plugin](en.md#a-first-plugin) |
| … change a text | `@tr("…")` in the `.slint` file and its line in `tools/lang.py`: [Texts and languages](en.md#texts-and-languages) |

Every file says in its first lines what it is for, and has its tests at the end. What the user does with mouse and keys is tested in `src/app/tests.rs`: with the real window, but without a screen. For most changes there is a test there that can be copied.

## Every file

### The program itself: `src/`

| File | What is in it |
|---|---|
| `main.rs`, `starter.rs`, `starter/window.rs` | the file that is started; on Linux the small program that loads the real one, and its window for "this is missing" |
| `lib.rs`, `entry.rs` | the list of the parts; the beginning of the program itself |
| `start.rs`, `command.rs` | the command line; what is done without a window |
| `handover.rs` | wishes for the window that runs already |
| `keeps.rs`, `settings.rs` | where our files lie; the settings |
| `integrate.rs` | the entry in the start menu |
| `dirs.rs`, `layout.rs`, `pick.rs` | folders and the tree; places of the tiles; the selection |
| `decode.rs`, `layers.rs`, `video.rs` | pictures for the window; those with layers, through the plugin; videos |
| `names.rs` | new names from a pattern, folders by date |
| `notes.rs`, `fields.rs`, `blocks.rs`, `held.rs` | title, tags, stars and the like as one set; every single field of EXIF, XMP and IPTC; the blocks of data in HEIC and AVIF; a file on the disk or only in the memory |
| `camera.rs`, `seen.rs` | what the sidebar says about the camera, and about what a model saw |
| `describe.rs` | writes into the database of the script photo-describe |
| `sealed.rs` | encrypted pictures: opened only in the memory |
| `plugins.rs`, `programs.rs` | our plugins and those of others; the programs for "Open with" |
| `system_colours.rs`, `texts.rs`, `wheel.rs` | the colours of the system; numbers and dates as text; whole notches of the mouse wheel |

### Connecting window and work: `src/app/`

| File | What is in it |
|---|---|
| `mod.rs` | `App`, `State`, start, `connect`, `take_news`, `show` |
| `work.rs` | `News`, `Tell`, `Job` and most threads |
| `grid.rs`, `folders.rs`, `panes.rs` | the pictures; opening folders, the tree; two folders side by side |
| `mouse.rs`, `system_drag.rs` | clicking, selecting, dragging; dragging out of the window on Windows and macOS |
| `actions.rs` | menu, keys, and what comes back from a job |
| `search.rs`, `alike.rs`, `marks.rs` | search and filters; pictures that are alike; rejected and marked pictures |
| `preview.rs`, `compare.rs`, `playing.rs`, `side.rs` | one picture large; two to four side by side; videos below the mouse; the sidebar |
| `sorting.rs`, `naming.rs`, `notes.rs`, `tidy.rs` | quick sorting; new names; the window for title and tags; extra data and smaller files |
| `views.rs`, `calendar.rs`, `map.rs` | the two pages in the middle of the window, and what they share |
| `describing.rs`, `matrix.rs`, `ollama.rs`, `places.rs`, `digikam.rs` | descriptions by AI, comparing models, setting Ollama up, names of places, digiKam |
| `options.rs`, `extensions.rs`, `skins.rs`, `about.rs`, `tray.rs` | the settings; the page of the plugins; skins; "About"; the icon beside the clock |
| `foreign.rs`, `openers.rs`, `sealed.rs`, `front.rs` | plugins of others; "Open with"; asking for a password; bringing the window to the front |
| `tests.rs` | the window without a screen |

### The larger subjects

| Folder | Files |
|---|---|
| `src/ops/` | `plan.rs` what would happen · `run.rs` copying, moving, renaming · `bin.rs` the bin · `edit.rs` writing notes · `clean.rs` taking data out · `shrink.rs` smaller files · `action.rs` plugins of others · `journal.rs` taking back · `testing.rs` helpers for tests |
| `src/index/` | `mod.rs` the database and searching in it · `keeper.rs` keeps it up to date · `details.rs` what stands in a file · `query.rs` the search language · `words.rs` accents and names in three languages · `names.rs` file names where there is no index · `alike.rs` what looks the same · `shots.rs` for calendar and map |
| `src/thumbs/` | `mod.rs` the `Loader` · `shared.rs` the store of the Linux desktops · `store.rs` our own one |
| `src/describing/` | `run.rs` goes through the pictures · `ask.rs`, `answer.rs` question and answer · `store.rs` the database · `goals.rs`, `inside.rs` where a description is written · `translate.rs` · `series.rs` photos taken in one go · `labels.rs` tags out of the answer · `geo.rs`, `geo_load.rs` names of places · `digikam.rs` · `matrix.rs` comparing models |
| `src/ai/` | `server.rs` the servers with models, through the plugins · `ollama.rs` starts and ends it · `net.rs` how far an address is |

### The windows: `ui/`

| File | What is in it |
|---|---|
| `main.slint` | the main window with its menus; all others are put together here |
| `theme.slint`, `controls.slint`, `tr.slint` | colours, sizes and icons; buttons and fields; texts that Rust shows |
| `pane.slint`, `grid.slint`, `tree.slint`, `side.slint`, `filters.slint`, `drops.slint` | a folder with its path; the tiles; the tree; the sidebar; the filters; places that take what is dragged |
| `settings_window.slint`, `settings_texts.slint` | what the settings window of exocommon gets from us |
| `dialogs.slint` | the small questions: a line of text, a name that is taken, yes or no, a folder to choose |
| `names.slint`, `said.slint`, `about_scene.slint` | new names (`naming.rs`); the text of a plugin (`foreign.rs`); the picture on top of "About" |
| all others | one window or page each, with the same name as its file in `src/app/` |

### Everything else

| Folder | What is in it |
|---|---|
| `plugins/` | one folder for each plugin with its `plugin.toml`. `common/` is shared by the two for AI. `example-program` and `example-library` are there to begin with; they come along switched off |
| `lang/`, `tools/lang.py` | the translations, and the one list they are made of |
| `tools/` | `pack-*.sh`, `make-appimage.sh`, `make-mac-app.sh` the packages · `map-data.py` the simple map · `ci-run.sh` for GitHub |
| `build.rs` | turns the `.slint` files into Rust |
| `docs/` | the user guide and these pages |

### In the other two projects

| Where | What is in it |
|---|---|
| ExoImageViewer, `crates/exoimage-core/` | `image_io/` reading and writing picture files and their data · `filetypes.rs` which files are pictures · `small.rs` small pictures · `plugins/` finding and running plugins · `setup/` Ollama |
| exocommon | `src/settings.rs`, `ui/` the settings window · `src/storage.rs`, `place/` the places of settings and data · `skins/` · `src/tray.rs` the icon beside the clock · `slint-compiler/`, `slint-winit/` two parts of Slint with small changes |
