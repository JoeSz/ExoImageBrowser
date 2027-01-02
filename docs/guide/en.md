# ExoImageBrowser: user guide

Languages: English · [Magyar](hu.md) · [Deutsch](de.md)

ExoImageBrowser is for looking through, sorting and tidying up your photos, on Linux, Windows and macOS. It works alone, or together with the image viewer [ExoImageViewer](https://github.com/JoeSz/ExoImageViewer).

![The main window: folder tree, pictures, sidebar](pictures/main-en.webp)

**Contents:** [First steps](#first-steps) · [The window](#the-window) · [Keys and mouse](#keys-and-mouse) · [Moving pictures by dragging](#moving-pictures-by-dragging) · [Two folders side by side](#two-folders-side-by-side) · [Quick sorting](#quick-sorting) · [Search and filters](#search-and-filters) · [Pictures that are alike, and comparing](#pictures-that-are-alike-and-comparing) · [Calendar](#calendar) · [Map](#map) · [Title, tags, day, place](#title-tags-day-place) · [Smaller files, and no extra data](#smaller-files-and-no-extra-data) · [Descriptions by AI](#descriptions-by-ai) · [Encrypted pictures](#encrypted-pictures) · [Plugins](#plugins) · [Appearance](#appearance) · [The settings, page by page](#the-settings-page-by-page) · [Command line](#command-line) · [Where are the settings?](#where-are-the-settings)

## First steps

Nothing has to be installed: unpack the program and start it. At the left there is the **folder tree**, in the middle the pictures, at the right the sidebar with what is known about a picture. A click on a folder shows its pictures; the arrow or a double click opens it in the tree.

If it shall be in the menu of the system, too: **Settings → General → Integrate into the system**. On Linux it also goes into "Open with" of folders, on Windows into their menu. The same button takes it out again. A newer AppImage in the same folder keeps the entry.

**The program never deletes anything by itself.** What you delete goes into the bin, and **Ctrl+Z** takes back the last 50 steps. Keep a backup of important photos all the same.

## The window

- **At the top:** back, forward, one folder up; the path (a click on a part goes there, the pencil or **Ctrl+L** lets you type it); the search field; the pictures of the folders inside, too; only the marked ones; the order; pictures or a list; light or dark; the menu.
- **At the far left:** looking through, **quick sorting**, **two panes**, **pictures that are alike**, the **calendar**, the **map**; at the bottom the **journal** and the settings.
- **The folder tree** with your drives, and beside it the tab **Filters**. A right click on a folder makes a new one inside, renames it, makes it a favourite one, takes it into the index, or shows only this folder in the tree. **F9** hides the tree.
- **In the middle** the pictures. A RAW file and its JPEG are one tile. Videos have a small picture and their length; while the mouse rests on one you see it run through: three pictures in a second, in ten seconds at most, then from the beginning again (this needs ffmpeg).
- **The sidebar** (**Alt+Enter**) is built like the properties of ExoImageViewer: the preview, the histogram, and a card each for the camera (with aperture, exposure time, ISO and focal length), the file, the description with stars and tags, **Description by AI**, and the place. **Details** has all of it line by line, in groups: file, camera, exposure, description (title and description in every language, what Dolphin keeps beside the file, author, copyright, program) and position; **More EXIF data** opens all other values, with the English names of the standard. A double click on a value copies it, **Copy all** everything. A click on one of the small words (tags, categories, quality, place, series …) searches for all pictures that have the same. The place can be opened in your browser on the map of five services, and **Load map** shows it on a small map: only a click does that. A click on the title of a card closes it.
- **Width:** drag the edge of the folder tree or of the sidebar with the mouse; the width is remembered. A double click on the edge brings back the usual one, **Usual widths of the sidebars** in the menu (⋮) or under **Settings → View** both.
- **In the corners of the pictures** stand the size of the file (upper left) and its kind (upper right), with a small sign for a picture or a video; the dimensions are at the lower right, the length of a video at the lower left. On a small picture what has no room is left out; the size of the file stays longest. **Settings → View** can leave only the kind on the pictures, and on its own take away the resolution below the name.
- **Description by AI** has everything that the model wrote about the picture, here or with the script photo-describe: title, description and tags, also in the second language, categories, kind, number of people, quality with the faults it saw, place (with a note if it is only estimated), a warning of personal data, the series and the pictures alike with the best one, and the text on the picture. What is written in the picture always comes first; the database of photo-describe only adds what is missing there. **Settings → Index** switches the database off for the sidebar. If the model has not seen the picture yet, it says so. While a plugin for AI is on, there is a button, too: **Describe with AI**, or **Again with AI**. It is about this one picture and starts at once with the model of the last time; the window opens only if a model has to be chosen, or if the picture would go into the internet.
- **An icon beside the clock:** **Settings → General** switches it on. Without it the program ends with its window. With it, when you close the window, the program stays there, and the index goes on. A click brings the window back, and so does starting the program once more; its menu has your favourite folders, and **Quit** ends the program (as does **Ctrl+Q**). It has one colour, light or dark as the panel needs it. The list **Colour of that icon** makes it always light or always dark, whatever else is set, or coloured. With the icon there is always only one instance; without it the switch **Only one instance** decides. Where the desktop has no place for such icons, the program ends with its window.
- **At the bottom:** how many are selected, the picture below the mouse, how far work in the background is, and the size of the small pictures.

A double click opens a picture in ExoImageViewer if it is there, otherwise in the large preview; **Settings → Programs** can name another one. **Open with** and **Edit** in the menu of a picture list the programs of your computer, with **Another program…** at the end. For more than ten pictures at once you are asked first. **Ctrl+Shift+B** in the viewer leads back to it.

![The menu of a picture with the programs of the computer](pictures/open-with-en.webp)

## Keys and mouse

| Key | What it does |
|---|---|
| **arrows**, **PageUp**, **PageDown**, **Home**, **End** | go through the pictures; with **Shift** they are selected |
| **Enter**, double click | open in the image viewer |
| **F3** | large preview |
| **Space**, **Insert** | select or not; Insert also goes on to the next one |
| **Ctrl+A**, **Esc**, **\*** | all, none, the other ones |
| **+**, **-** | select, deselect by a pattern (`*.png IMG_21*`) |
| **Ctrl+C**, **Ctrl+X**, **Ctrl+V** | copy, cut, paste files |
| **F5**, **F6** | copy, move to a folder; with two panes to the other one |
| **Ctrl+1 … Ctrl+0**, **Alt+1 … Alt+0** | copy, move to a favourite folder |
| **Delete**, **Shift+Delete** | into the bin; delete for good (asks first) |
| **Ctrl+Z**, **Ctrl+Shift+Z** | undo; the previous selection again |
| **F2** | rename; several pictures with a pattern |
| **F7** | new folder |
| **Q**, **Shift+Q** | mark or not; only the marked ones |
| **Ctrl+F** | search |
| **Ctrl+I** | title, tags, day, place, author |
| **Ctrl+F3** | quick sorting |
| **Ctrl+F4**, **Tab** | two panes; go to the other one |
| **Ctrl+F5**, **Ctrl+F6** | pictures that are alike; pictures like this one |
| **Ctrl+B** | among pictures that are alike: this is the best one of its group |
| **F1** | about: version, GitHub page, user guide, whether there is a newer version, and a penguin that tidies up |
| **F8** | compare |
| **F4** or **Ctrl+E** | edit in another program |
| **Ctrl+F1**, **Ctrl+F2** | pictures, list |
| **F9**, **Alt+Enter** | folder tree, sidebar |
| **F11** | full screen |
| **Backspace**, **Alt+Left**, **Alt+Right** | one folder up, back, forward |
| **Ctrl+L** | type the path |
| **Ctrl+R** | read again |
| **Ctrl+,** | settings |
| **Shift+F10** | menu |
| **Ctrl+Q** | quit |

![About: the penguin has tidied up](pictures/about-en.webp)

The mouse: a click selects, **Ctrl** and **Shift** add as usual. **Drag with the right button** over pictures to select all that you touch; from an empty place the left button draws a frame. A short right click on a picture selects it or not, a long one opens the menu. A right click on an empty place opens the menu of the folder and the program (paste, new folder, settings); the button **⋯** at the top right has the same one. When the mouse rests on a **video** or a moving picture, it plays on its tile, without sound; when it rests on an icon, its name appears beside it. **Ctrl** + wheel changes the size of the pictures.

## Moving pictures by dragging

![Dragging a folder in the tree](pictures/drag-en.webp)

Pictures and whole folders can be dragged onto the tree, the path, the tile of a folder, the bin or "New folder", also from and into other programs. Usually they are moved, with **Ctrl** copied; **Settings → General** can turn that around.

While dragging, an amber frame with "from here" shows where it began, and below the target a place opens for it. Hold still above a closed folder, and it opens.

**You have changed your mind?** Press **Esc**, or let go where you took it from. A folder can also be let go above the pictures. Then nothing happens, and folders that opened on the way close again.

A copy to another disk is checked before the original goes. When there is a file with the same name already, you see both pictures side by side and are asked what to do.

## Two folders side by side

![Two panes](pictures/panes-en.webp)

**Ctrl+F4** shows a second folder beside the first one. **Tab** goes to the other side, **F5** copies there, **F6** moves there, and you can drag from one to the other.

**The journal** at the lower left keeps the last 50 steps: what was moved, copied, renamed, deleted or written into pictures. **Ctrl+Z** takes back the last one, also after the program was closed.

**Marks** (**Q**) stay with a picture, also when it is moved. They help when something shall be picked out over several days: **Shift+Q** shows only the marked ones.

## Quick sorting

![Quick sorting](pictures/sort-en.webp)

**Ctrl+F3**: one picture is shown large, and one key sends it to its place.

- **1 … 0**: move to this favourite folder, with **Ctrl** copy. A right click in the tree makes a folder a favourite one ("Make it a favourite folder"), or **Settings → Favourite folders**.
- **R**: to the same place as the one before.
- **Space**: it stays, the next one comes.
- **X**: a reject. It is only marked; at the end all of them go into the bin together.
- **Delete**: into the bin at once.

## Search and filters

![Searching with the filters](pictures/search-en.webp)

**Ctrl+F** searches in the folder you are in and below it, or after a click on **Here** it searches **Everywhere**. File names are found in every folder. When nothing fits exactly, words with a letter or two wrong are understood, too.

It can do more where a folder is in the **index**: titles, descriptions, tags, dates, places, cameras, stars. The index is made in the background, at first of your folder for pictures. A right click in the tree takes in another folder ("Take into the index").

| You type | It finds |
|---|---|
| `dog beach` | both words |
| `"cool morning"` | exactly this |
| `-cat` | without this |
| `year:2024`, `year:2020-2024` | taken then |
| `tag:dog+sea` | has both tags |
| `place:"Lake Balaton"` | taken there |
| `stars:4+` | at least 4 stars |
| `map:46.8,17.9,47,18.2` | taken in this area: south, west, north, east (the map writes this by itself) |
| `date:2024-07-15`, `month:7`, `season:summer` | by the day |
| `camera:canon`, `folder:holiday` | of this camera, in such a folder |
| `text:balaton`, `quality:good`, `people:3+` | what a model has found: text on the picture, quality, how many people |
| `described:no` | without a description yet |
| `media:video`, `ext:png` | videos, PNG files |

The same with a click: the tab **Filters** beside the folder tree shows every value with its number of pictures. **Ctrl** + click leaves it out, **Shift** + click on a tag wants it together with the others.

## Pictures that are alike, and comparing

![Pictures that are alike, in groups](pictures/alike-en.webp)

**Ctrl+F5** puts pictures that are alike into groups: the same file twice, smaller or turned copies, photos taken one after the other. The best one comes first in each group and has a star in its lower left corner. Below every picture stands its folder, too; if it is too long its beginning is left out, and pointing at it with the mouse shows all of it. The same is done by the button with the pile of pictures, at the left and in the bar above. The slider says how much alike they have to be. **Select the others** takes all but the best of each group; what happens with them is your decision.

If you think that another picture is the best one, choose it and press **Ctrl+B** (or **This is the best one** in the menu; while comparing the button, or **B**). The program remembers it, also when the picture is moved or renamed. Press it once more, and the program decides again.

**Ctrl+F6** looks for pictures like the current one.

![Two pictures side by side](pictures/compare-en.webp)

**F8** puts two to four pictures side by side: the wheel zooms all of them, **Delete** sends the current one into the bin. A turned copy is shown the same way up as the first one, with a note by how much it was turned; the file is not changed.

**Settings → Pictures that are alike** can make sure that one picture of a group always stays, and names folders nothing is deleted from.

## Calendar

The button with the calendar on the left shows a month: each day with its best picture and how many there are. The arrows (or **left** and **right**) go to the month before or after, **Year** shows twelve months at once, and the list on the left goes directly to one. A click on a day shows its pictures below; **Show these pictures** (or a double click) brings them into the window, from all folders. **Esc** leads back.

![The calendar](pictures/calendar-en.webp)

It takes the day from the camera, or the one a model has found. The best picture is the one with the most stars, then the one with the best quality in the descriptions, then the largest. Pictures without a day are only counted.

## Map

The button with the map shows where the pictures were taken. Pictures that lie near each other are one bubble with their number; drag the map with the mouse, and make it larger with the wheel or a double click. A click on a bubble shows the place, the years and some of its pictures at the right; **Show these pictures** brings all of them into the window.

![The map](pictures/map-en.webp)

- **The simple map** comes with the program and needs no internet: land, water, rivers and borders. The names of towns are there once the data of places has been loaded (see **Descriptions by AI**).
- **OpenStreetMap** has streets and houses, but it comes from the internet. **It is off until you switch it on** beside the map. The server then sees which part of the map you look at; nothing about your pictures goes there. The squares appear one after the other, those in the middle first; until then the map of the step before stands there, enlarged. What was loaded once is kept in the folder of the settings and is not loaded again so soon.

Both the calendar and the map show the pictures of the index (**Settings → Index**), and both are plugins: whoever does not need them switches them off, and the button is gone.

## Title, tags, day, place

![Title, tags, day and place of a picture](pictures/notes-en.webp)

**Ctrl+I** changes what is written about one picture or many at once: title, description, tags, stars, the day it was taken, place, author, copyright. It goes into the file, so other programs see it, too. For a camera with a wrong clock the time can be moved. **The files** in the menu has more:

- **All fields (EXIF, IPTC, XMP)…**: every single one.
- **Into folders by date…**: four ways to part them, with a preview.

**New names from a pattern:** select several pictures and press **F2**. For example `{date} {place} {number:3}`. There are `{date}`, `{time}`, `{year}`, `{month}`, `{day}`, `{place}`, `{title}`, `{name}` (the old one) and `{number}`; the preview shows every new name before anything is renamed.

## Smaller files, and no extra data

![Making files smaller](pictures/smaller-en.webp)

**The files → Make the files smaller…** works on the selected pictures or on the whole folder:

- **Without loss:** the same pixels, only packed better. A few percent.
- **Lower quality:** much smaller. With 85 the difference can hardly be seen. **Try with the current one** shows both side by side, before anything happens.

Size, date, tags and all data stay. The originals go into the bin, so the space is free only when it is emptied. Motion photos and HDR photos are left out, HEIC only comes along if you say so.

**The files → Take the extra data out…** is for pictures that you give away. **Only the place (GPS)**, or **Everything**: camera, day, title, tags, comments. Either from the files themselves, or as **clean copies into a folder**; then your own pictures stay as they are.

## Descriptions by AI

![The window for descriptions by AI](pictures/ai-en.webp)

Right click on a folder, or hold the right button on the selected pictures: **Descriptions by AI…** A model writes title, description and tags, judges the quality and reads the text on the picture. All of it can be searched afterwards.

- The model runs on your own computer: **Ollama**, **LM Studio** or **Lemonade** is needed, with a model that sees pictures. No picture leaves your computer. (A model in the internet needs a plugin of its own, see **Plugins**.)
- **If you have no such program yet:** in this window and under **Settings → Descriptions by AI** the button **Set it up for me…** loads, sets up and starts Ollama with a model that understands pictures, after one single question. It says how much is loaded and where it goes; you can stop it, and it goes on from there later. It starts when it is needed, ends together with the program, and one button removes it again. ExoImageViewer uses the same one, nothing is loaded twice.
- The models that are offered are only recommendations: every model of ollama.com can be loaded by its name.
- The descriptions are made in English and then translated into Hungarian or German. You choose both models.
- Stop at any time, it goes on from there later. What you have written by hand stays.
- **Names of places** are made of the coordinates, without the internet. The data for it is needed once: the button **Load (14 MB)** does everything (GeoNames, CC BY 4.0).
- **Compare models…**: several models describe the same pictures, and you see the results side by side.
- **Settings → Descriptions by AI** can also write them into the pictures, and give them to Dolphin and digiKam.

The database of the descriptions is the one of photo-describe; both programs can be used in turn.

## Encrypted pictures

Pictures that are encrypted with a password (such as `holiday.jpg.age`, the format **age**; ExoImageViewer makes them, too) are shown among the others, with a lock in place of the picture.

![Encrypted pictures, open and still locked](pictures/locked-en.webp)

- **Opening:** a double click or **Enter**, then the password, and the key file if there is one. If the password fits, the usual small picture appears, with a small green lock in its upper right corner. It is tried with the other encrypted pictures, too.
- After that it can be seen in the large preview (**F3**) and when comparing (**F8**). Another double click opens it in ExoImageViewer, which gets the password as well.
- **Everything else as with other pictures:** title, description, tags, stars, day and place can be changed, a model can describe them, they can be made smaller or lose their extra data, and they are found by the search, the calendar, the map and the search for similar pictures. The only difference is how they lie on the disk: after every change the picture is encrypted again with the same password. That takes about two seconds for each picture.
- **Safety:** the password and everything that was decrypted are only in the memory, until the program ends. **Forget the passwords of encrypted pictures** in the menu does that earlier. Neither their small pictures nor what stands in them come into the store of small pictures, the index or the database. That is why they are found only by name after the next start, until you have typed a password: then the program opens the others that it fits to by itself, in the background.
- They can be moved, copied, renamed and deleted like the others.
- **What the model says** stands only in the picture itself, not in the database: title, description and tags, the text on the picture and the second language, all of it encrypted. What you have written yourself stays when the model looks at it once more.
- **Undo** (**Ctrl+Z**) brings back changed notes only until the program ends, because the list on the disk says nothing about them.
- **Other programs** cannot read them; **F4** opens them in ExoImageViewer, which changes them and encrypts them again.
- Opening one takes about a second, because the password is slow on purpose; one is opened at a time, beginning with those that can be seen.

## Plugins

**Settings → Plugins** shows which plugins are switched on. A switch acts at once.

![The page of the plugins](pictures/extensions-en.webp)

- **AI on this computer:** descriptions and translations by the models of Ollama, LM Studio or Lemonade. It cannot reach the internet. It also starts Ollama when it is needed, and ends it with the program; one that it has not started is left alone.
- **AI in the internet:** the same by a service in the internet (OpenAI, or another one with its language), with your own key. **It is off until you switch it on.** Then it has a page of its own below this one, where you enter the service and the key; the key lies in the password store of the system. A model in the internet is only used if you choose it in the window for descriptions, which says where the pictures go. It may cost money.
- **Setting up Ollama:** loads Ollama and models for it, sets it up and removes it again. It is needed only once: when that is done you can switch it off, and descriptions and the comparison of models still work.
- **Photoshop, Krita, GIMP:** shows the files of these programs and of OpenRaster (`psd`, `psb`, `kra`, `ora`, `xcf`). If you switch it off, they are no longer listed in the folder.
- **Calendar** and **Map:** the two views with these names.
- **Encrypted pictures:** opens pictures that are encrypted with a password. If you switch it off, the passwords are forgotten at once, and a lock stands in place of the pictures.
- **Example (program)** and **Example (library):** for those who want to write a plugin of their own; their source lies beside them. **They are off,** and nobody else needs them. Switched on, they stand in the menu of a picture under **Plugins**: a black and white copy, size and brightness. [A first plugin](../developer/en.md#a-first-plugin).

The plugins lie in the folder `plugins` beside the program: if you copy the program to another place, take it along. **Plugins of others** can be put into the folder that is named on the page. They are off until you switch them on; then what they can do stands in the menu of a picture, under **Plugins**, also for several selected ones (the last entry there leads to this page). A picture as the result becomes a new file beside the original, which is never changed (**Ctrl+Z** takes the new file away again); a text opens in a window from which it can be copied. A plugin is a program like any other: switch on only those from people you trust. An encrypted picture that you have opened is handed over in the memory, and the result is encrypted as well; a plugin that needs the file itself cannot read it. [How they work](../developer/en.md#plugins).

## Appearance

![The page of the skins](pictures/appearance-en.webp)

**Settings → Appearance**: light, dark or the colours of the system, and **skins** with other colours and icons. The usual look is Papirus: coloured icons as in the viewer. Seventeen skins come with the program; **Szalon** brings back the earlier thin line icons. Your own ones belong into the folder that is shown there. [How to make one](https://github.com/JoeSz/ExoImageViewer/blob/main/docs/skins.md). **The colours of every skin can be changed**, too: they stand below the skins. A click on one opens a small colour picker, where its value (`#c58be6`) can be typed, too. It counts for this skin, separately for light and dark, and the skin itself stays as it is; each colour can be taken back, or all at once. The **icons** can be those of another skin. How the pictures lie is chosen on the page **View**: a grid, columns or filled rows.

## The settings, page by page

**Ctrl+,** opens them. **Everything counts at once**: a switch when it is clicked, a line when you leave it or press **Enter**. The search at the top left (**Ctrl+F**) finds a page or a single setting. **Esc** closes the window.

| Page | What is there |
|---|---|
| **General** | the size of the letters (lines, buttons and menus grow along); an icon beside the clock (usually off), its look (one colour or coloured), and whether the program stays there when its window is closed; whether there is only one instance; whether dragged pictures are moved or copied; the entry in the start menu |
| **View** | how the pictures lie (grid, columns, filled rows), whole pictures or filled tiles, names, file size and dimensions on the pictures, RAW and JPEG as one, whether videos play under the mouse, whether the next folder follows after the last picture, folder tree and sidebar, and their usual widths |
| **Appearance** | light or dark, the language, the icon of the program, skins, colours of your own |
| **Index** | the folders whose pictures are collected, names of folders to leave out, how far it is, making it anew, where the index and the database of descriptions lie |
| **Pictures that are alike** | whether one of a group always stays, and folders nothing is deleted from |
| **Descriptions by AI** | setting up Ollama, another model, the address of a server, the size of the picture for the model, a question of your own, copyright and author, Dolphin and digiKam |
| **Favourite folders** | the ten folders for **Ctrl** and **Alt** with a number, and for quick sorting |
| **Programs** | what opens a picture with a double click and what edits it (**F4**), typed in or chosen from the programs of your computer, and where `ffmpeg` is for videos |
| **Plugins** | what is switched on. A plugin with settings has a page of its own below: **AI in the internet** (the service and your key), **Map** (OpenStreetMap, the address of the map) |
| **Storage** | where the settings and the data of the program lie ([more](#where-are-the-settings)) |

## Command line

```bash
exoimagebrowser --search dog year:2024 place:"Lake Balaton"   # prints the pictures
exoimagebrowser --search dog --open                           # shows them in the window
exoimagebrowser --index-only                                  # brings the index up to date
exoimagebrowser --search dog --in ~/Pictures/2024 --limit 20   # only below this folder, at most 20
exoimagebrowser --search dog --null | xargs -0 cp -t /tmp/dogs # to another program: only the paths, all of them
exoimagebrowser --integrate                                   # into the start menu; --remove-integration takes it out
exoimagebrowser --help                                        # everything it can do
```

Every argument after `--search` is a condition, as in the search field. On a screen it shows at most 50 pictures with their descriptions (`--limit 0`: all). The exit code is 0 when something was found, 1 when not, 2 after an error. On Windows `cmd` and PowerShell do not wait for a program with a window: `start /wait`, or `| more`.

## Where are the settings?

There are two folders, and **Settings → Storage** shows both and lets you choose another place for each of them:

| | What is in it | Usual on Linux | Usual on Windows | Beside the program |
|---|---|---|---|---|
| **Settings** | what you have set, plugins and skins of your own; small, worth a backup | `~/.config/exo/browser` | `%APPDATA%\exo\browser` | `exo-data/browser/settings` |
| **Data** | the index, the journal for undoing, marks, descriptions, the map, on Windows the small pictures, too; can be large | `~/.local/share/exo/browser` | `%LOCALAPPDATA%\exo\browser` | `exo-data/browser/data` |

![The page Storage](pictures/storage-en.webp)

- **If you have chosen nothing,** the settings of a new program lie beside it if it can write there, otherwise in your user folder; the data lie in your user folder.
- **From version 0.33 or older** everything comes along at the first start. What was beside the program (`exoimagebrowser-data`) stays beside it, now in `exo-data/browser`. Small files are copied and compared, and the old ones stay until you delete them on this page; what is large and can be loaded again (small pictures, map, names of places) is moved.
- **Another place:** choose it, say whether what is there shall come along, and press **Restart now**, or just go on: it is done at the next start. Nothing is ever written over.
- **If the program is open a second time,** also in an older version, nothing is moved. It says so, and does it at the next start at which it is alone.
- **If a folder that you have chosen is missing,** perhaps because its disk is not plugged in, the program asks before it begins anything elsewhere.
- **Ollama and models** are left where they are if your computer has the common folder of AI programs (`~/.ai`).

The index can be made anew at any time; what counts is in the pictures themselves.
