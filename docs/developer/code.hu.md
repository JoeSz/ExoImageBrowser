# A forráskód

Nyelvek: [English](code.en.md) · Magyar · [Deutsch](code.de.md)

Annak, aki először nyitja meg ezt a kódot: mi hol van, mi történik az indítás és a képernyőn megjelenő képek között, kihez mi tartozik, és hol érdemes elkezdeni egy módosítást. A fordítás lépései a [Fordítás friss rendszeren](building.hu.md) oldalon vannak, a módosítások szabályai a [Fejlesztőknek](hu.md#változtatás-a-programon) oldalon.

**Tartalom:** [Öt percben](#öt-percben) · [Az indítástól a képekig](#az-indítástól-a-képekig) · [A fő típusok](#a-fő-típusok) · [A szálak](#a-szálak) · [Hol kezdd](#hol-kezdd) · [Minden fájl](#minden-fájl)

## Öt percben

- **Három réteg.** Az `ui/` rajzol. A `src/app/` összeköt: átveszi, amit az egér és a billentyűk csinálnak, és az eredményt az ablakba teszi. A `src/` többi része végzi a munkát, és nem tud az ablakról.
- **Egy szál az ablaké.** Ezen semmi lassú nem fut. A munka más szálakra megy, azok egy `News` üzenetet küldenek vissza.
- **Minden az útvonalról szól.** Egy kép a fájljának az útvonala. Nincs könyvtár, ahová importálni kellene a képeket, az indexet pedig bármikor el lehet dobni.
- **Ami fájlt módosít, az egy `Job`.** Egyetlen szál végzi őket, egymás után, és mindegyik megadja azokat a lépéseket, amelyekkel vissza lehet vonni.
- **Két másik projekt is be van építve:** az `exoimage-core` (képfájlok olvasása és írása, bővítmények futtatása) az [ExoImageViewerből](https://github.com/JoeSz/ExoImageViewer), és az [exocommon](https://github.com/JoeSz/exocommon) (beállítás-ablak, skinek, menük, ikon az óra mellett, a fájlok helye).

Ezeket a fájlokat érdemes először elolvasni, ebben a sorrendben: `src/layout.rs` (csak számok, könnyű követni), `src/app/folders.rs`, `src/app/grid.rs`, a `src/app/work.rs` eleje, végül a `take_news` a `src/app/mod.rs`-ben, ahol minden összefut.

## Az indítástól a képekig

```mermaid
sequenceDiagram
    participant W as az ablak szála
    participant B as a háttérben
    W->>W: starter.rs → entry.rs → app::run
    W->>B: open_folder → work::read_folder
    B-->>W: News::Listed (fájlok, az első méretek)
    W->>W: take_files → layout::arrange → Grid::show
    W->>B: Loader: ezek látszanak
    B-->>W: News::Thumbs (néhány elkészült)
    W->>W: a Grid::show a csempékbe teszi őket
```

1. **A fájl, amelyet elindítanak.** Linuxon a `src/main.rs` a `src/starter.rs`-t hívja. Ez betölti az igazi programot, az `exoimagebrowser.app` könyvtárat, és ha ez nem sikerül, egy saját ablakban kiírja, mi hiányzik. Windowson és macOS-en a `main.rs` egyenesen továbbmegy.
2. **A `src/entry.rs`** a `start::parse`-szal olvassa a parancssort. A `--search`, a `--index-only` és a hasonlók a `src/command.rs` dolga, ablak nélkül. Ha már van ablaka a programnak, a `src/handover.rs` annak adhatja át a kérést, és ez az indítás véget ér.
3. **Az `app::run`** a `src/app/mod.rs`-ben megnyitja a beállítások és az adatok helyét (`src/keeps.rs`), létrehozza az ablakot és az `App`-ot, és addig futtatja a Slint ciklusát, amíg az ablakot be nem zárják.
4. **Az `App::new`** beolvassa a beállításokat, elindítja a szálakat, bekötja az ablak minden visszahívását (`connect`), és megnyitja az utolsó mappát.
5. **Az `open_folder`** a `src/app/folders.rs`-ben új sorszámot ad a mappának (`round`), kiüríti a rácsot, és a `work::read_folder`-rel beolvastatja a mappát. A válasz `News::Listed` alakban jön, az első képek szélességével és magasságával együtt, hogy semmi ne ugorjon el. A többi `News::Pixels` alakban követi. A régi sorszámú válasz eldobódik: a felhasználó már továbbment.
6. **A `take_files`** átadja a fájlokat a `Grid`-nek. Ez rendezi őket, a `layout::arrange` pedig minden kép szélességéből és magasságából kiszámolja, melyik csempe hol van. Ezek csak számok, még semmi nincs kirajzolva.
7. **Az `App::show`** a rács látható részével hívja a `Grid::show`-t. Csak ezeknek a képeknek van csempéjük az ablakban, és amelyik kigördül, azt a következő kép kapja meg.
8. **A kis képek.** A `Grid::show` megmondja a `Loader`-nek (`src/thumbs/mod.rs`), mi látszik. A szálai előbb ezeket veszik, aztán a legközelebbieket, végül a mappa többi részét: a lemezen lévő tárolóból, vagy a `decode::thumbnail` készíti el. A `News::Thumbs` csak annyit mond, hogy valami elkészült. A `take_news` újra meghívja a `show`-t, és a csempék megkapják a képüket.

A görgetés a 7. lépésnél kezdődik, a képek másik mérete a 6.-nál, a keresés szintén a 6.-nál, csak mappa helyett az indexből jönnek a fájlok.

## A fő típusok

| Típus | Hol | Mi ez, és kihez tartozik |
|---|---|---|
| `MainWindow` | `ui/main.slint` | az ablak. A Rust-típust a Slint készíti belőle; a tulajdonságait beállítjuk, a visszahívásai jönnek |
| `App` | `src/app/mod.rs` | a program az ablak mögött, ablakonként egy. Az `app::run` tartja egy `Rc`-ben; a visszahívások és az időzítők csak gyengén hivatkoznak rá, így az ablakkal együtt megszűnik |
| `State` | `src/app/mod.rs` | minden, ami változik: beállítások, mappa, rács, fa, keresés, nyitott párbeszédek. Az `App::st`-ben van, egy `RefCell`-ben: csak rövid időre kérd kölcsön, és soha ne akkor, amikor olyat hívsz, ami maga is kölcsönkéri |
| `Pane` | `src/app/panes.rs` | ami a két egymás melletti mappa közül a másiké. Minden kód az aktív oldalon dolgozik; a `with_other` egy pillanatra megcseréli a kettőt |
| `Grid` | `src/app/grid.rs` | egy mappa fájljai a sorrendjükben, a helyük, a kijelölés és a látható csempék |
| `Arranged`, `Shape` | `src/layout.rs` | melyik csempe hol van; mi van ezen a ponton; melyik van tőle jobbra |
| `Pick` | `src/pick.rs` | a kijelölés: a rács helyeinek sorszámai, és az aktuális kép |
| `Entry`, `Listing`, `Tree` | `src/dirs.rs` | egy fájl a méretével és a dátumával; egy beolvasott mappa; a bal oldali fa |
| `Loader`, `Cache` | `src/thumbs/mod.rs` | egy oldal kis képei, saját szálakkal; mögötte a lemezen lévő tároló |
| `News`, `Tell` | `src/app/work.rs` | amit a háttér az ablaknak mond, és az oda vezető út. A `Tell` bármelyik szálnak átadható másolatban |
| `Job`, `Outcome` | `src/app/work.rs`, `src/ops/run.rs` | egy feladat a fájlokkal, és hogy mi lett belőle: mi készült el, mi maradt ki és miért |
| `Entry`, `Back`, `Journal` | `src/ops/journal.rs` | egy lépés az elvégzett dolgok listájában; hogyan jut vissza egy-egy fájl; maga a lista |
| `Index` | `src/index/mod.rs` | az index SQLite-fájlja. A gondozó és a kereső (lásd lent) külön-külön nyitja meg |
| `Plugin`, `Answer` | exoimage-core, a `src/plugins.rs`-en át | egy megtalált bővítmény; amit válaszolt |
| `Settings` | `src/settings.rs` | a `settings.json` |
| `Storage` | exocommon, a `src/keeps.rs`-en át | hol vannak a saját fájljaink. Az útvonalat tőle kérd, soha ne rakd össze magad |

## A szálak

Az ablak állapota egyedül az ablaké; a többiek másolatot kapnak, és híreket küldenek. A kevés zár a `src/thumbs/mod.rs`, a `src/plugins.rs`, a `src/layers.rs`, a `src/sealed.rs`, a `src/video.rs` és a `src/ai/ollama.rs` fájlban van, és a napló körül.

| Szál | Hol | Mit csinál |
|---|---|---|
| az ablak | `src/app/` | minden, ami látszik |
| kis képek, `Loader`-enként 2-6 | `src/thumbs/mod.rs` | egy `Loader` a bal oldalé, egy a jobbé, egy a naptáré és a térképé; a szálak alszanak, amíg nincs dolguk |
| dolgozó | `worker` a `src/app/work.rs`-ben | minden `Job`-ot elvégez, egymás után |
| az index gondozója | `src/index/keeper.rs` | alacsony prioritással végigjárja a figyelt mappákat; fájlmásolás közben vár |
| kereső | `finder` a `src/app/search.rs`-ben | az indexben keres, és a szűrőkhöz számol |
| a képről | `about` a `src/app/work.rs`-ben | beolvassa, amit az oldalsáv mutat; csak az utolsó kép számít |
| nagy képek | `large_pictures` a `src/app/work.rs`-ben | előnézet és összehasonlítás |
| számláló | `counter` a `src/app/work.rs`-ben | a számok a fa mappái mellett |
| figyelő | `src/handover.rs` | átveszi egy később indított program kérését |
| rövidek | `thread::spawn`, ahol épp kell | egy kérdés, egy válasz: egy mappa, a rendszer párbeszédablaka, egy verziószám |

Két minta mindig visszatér. **„Csak az utolsó számít”:** a szál minden várakozó kérést kivesz a csatornájából, és csak az utolsót végzi el. **„Kell még?”:** a válasz magával hozza a kérdése sorszámát (`round`, `asked`), és a `take_news` kihagyja, amire már senki nem vár.

## Hol kezdd

| Ezt szeretnéd | Itt kezdd |
|---|---|
| … új pontot a kép menüjébe | `MenuItem` az `ui/main.slint`-ben, `root.act("my-word")` hívással, majd egy sor a `"my-word"` szóhoz a `src/app/actions.rs` `act` függvényében |
| … új billentyűt | `key` a `src/app/actions.rs`-ben; az előnézetnek, az összehasonlításnak és a gyors válogatásnak saját függvénye van a billentyűkhöz |
| … új beállítást | egy mező az alapértékével a `src/settings.rs`-ben, a sora a `src/app/options.rs` `list_all` és `take` függvényében, a szövege az `ui/settings_texts.slint`-ben; aminek azonnal történnie kell, az a `settings_changed`-ben van |
| … valami újat csinálni a fájlokkal | egy függvény a `src/ops/` alatt, amely `Outcome`-ot ad vissza a visszaúttal együtt; egy `Job` a `src/app/work.rs`-ben; amit a program mond róla, az a `src/app/actions.rs` `job_done` függvényében van |
| … valami újat mutatni egy képről | az `About` a `src/app/work.rs`-ben a háttérben olvassa be, a `src/app/side.rs` sorokat készít belőle, az `ui/side.slint` mutatja meg |
| … új mezőt a keresésbe | `Field` a `src/index/query.rs`-ben a neveivel, utána a jelentése a `src/index/mod.rs`-ben |
| … valami újat tárolni az indexben minden képről | a `src/index/details.rs` olvassa be, a tábla a `src/index/mod.rs`-ben van. Ha megváltozik a `VERSION`, az index újra elkészül |
| … másfajta fájlokat is mutatni | általában az `exoimage-core`-ban, vagy bővítményként, `[pictures]` résszel; hogy a böngésző mit mutat, azt a `src/decode.rs` mondja meg |
| … máshogy elrendezni a képeket | `src/layout.rs`, a tesztjeivel együtt |
| … új ablakot | egy saját `.slint` fájl, és egy ugyanolyan nevű fájl a `src/app/` alatt; a legkisebb a `said.slint` a `foreign.rs`-sel |
| … olyasmit, ami nem kell mindenkinek | [egy bővítmény](hu.md#az-első-bővítmény) |
| … egy szöveget átírni | `@tr("…")` a `.slint` fájlban, és a sora a `tools/lang.py`-ban: [Szövegek és nyelvek](hu.md#szövegek-és-nyelvek) |

Minden fájl az első soraiban elmondja, mire való, a tesztjei pedig a végén vannak. Amit a felhasználó egérrel és billentyűkkel csinál, azt a `src/app/tests.rs` teszteli: az igazi ablakkal, de képernyő nélkül. A legtöbb módosításhoz van ott egy teszt, amelyet le lehet másolni.

## Minden fájl

### Maga a program: `src/`

| Fájl | Mi van benne |
|---|---|
| `main.rs`, `starter.rs`, `starter/window.rs` | a fájl, amelyet elindítanak; Linuxon a kis program, amely az igazit betölti, és az ablaka, amely kiírja, mi hiányzik |
| `lib.rs`, `entry.rs` | a részek listája; magának a programnak a kezdete |
| `start.rs`, `command.rs` | a parancssor; ami ablak nélkül történik |
| `handover.rs` | kérések a már futó ablaknak |
| `keeps.rs`, `settings.rs` | hol vannak a saját fájljaink; a beállítások |
| `integrate.rs` | a bejegyzés a startmenüben |
| `dirs.rs`, `layout.rs`, `pick.rs` | mappák és a fa; a csempék helye; a kijelölés |
| `decode.rs`, `layers.rs`, `video.rs` | képek az ablaknak; a rétegesek, a bővítményen át; videók |
| `names.rs` | új nevek minta szerint, mappák dátum szerint |
| `notes.rs`, `fields.rs`, `blocks.rs`, `held.rs` | cím, címkék, csillagok és társaik egyben; az EXIF, az XMP és az IPTC minden egyes mezője; a HEIC és az AVIF adatblokkjai; egy fájl a lemezen vagy csak a memóriában |
| `camera.rs`, `seen.rs` | amit az oldalsáv a fényképezőgépről mond, és amit egy modell látott |
| `describe.rs` | a photo-describe szkript adatbázisába ír |
| `sealed.rs` | titkosított képek: csak a memóriában nyílnak meg |
| `plugins.rs`, `programs.rs` | a saját bővítményeink és a másokéi; a „Megnyitás ezzel” programjai |
| `system_colours.rs`, `texts.rs`, `wheel.rs` | a rendszer színei; számok és dátumok szövegként; az egérgörgő egész fokai |

### Az ablak és a munka összekötése: `src/app/`

| Fájl | Mi van benne |
|---|---|
| `mod.rs` | `App`, `State`, indítás, `connect`, `take_news`, `show` |
| `work.rs` | `News`, `Tell`, `Job` és a legtöbb szál |
| `grid.rs`, `folders.rs`, `panes.rs` | a képek; mappák megnyitása, a fa; két mappa egymás mellett |
| `mouse.rs`, `system_drag.rs` | kattintás, kijelölés, húzás; húzás az ablakon kívülre Windowson és macOS-en |
| `actions.rs` | menü, billentyűk, és ami egy feladatból visszajön |
| `search.rs`, `alike.rs`, `marks.rs` | keresés és szűrők; hasonló képek; kidobandó és megjelölt képek |
| `preview.rs`, `compare.rs`, `playing.rs`, `side.rs` | egy kép nagyban; kettő-négy egymás mellett; videók az egér alatt; az oldalsáv |
| `sorting.rs`, `naming.rs`, `notes.rs`, `tidy.rs` | gyors válogatás; új nevek; a cím és a címkék ablaka; plusz adatok és kisebb fájlok |
| `views.rs`, `calendar.rs`, `map.rs` | a két oldal az ablak közepén, és ami közös bennük |
| `describing.rs`, `matrix.rs`, `ollama.rs`, `places.rs`, `digikam.rs` | AI-leírás, modellek összehasonlítása, az Ollama beállítása, helynevek, digiKam |
| `options.rs`, `extensions.rs`, `skins.rs`, `about.rs`, `tray.rs` | a beállítások; a bővítmények oldala; skinek; a névjegy; az ikon az óra mellett |
| `foreign.rs`, `openers.rs`, `sealed.rs`, `front.rs` | mások bővítményei; „Megnyitás ezzel”; a jelszó kérése; az ablak előrehozása |
| `tests.rs` | az ablak képernyő nélkül |

### A nagyobb témák

| Mappa | Fájlok |
|---|---|
| `src/ops/` | `plan.rs` mi történne · `run.rs` másolás, áthelyezés, átnevezés · `bin.rs` a Kuka · `edit.rs` a jegyzetek írása · `clean.rs` adatok kivétele · `shrink.rs` kisebb fájlok · `action.rs` mások bővítményei · `journal.rs` visszavonás · `testing.rs` segítség a tesztekhez |
| `src/index/` | `mod.rs` az adatbázis és a keresés benne · `keeper.rs` naprakészen tartja · `details.rs` mi áll egy fájlban · `query.rs` a keresés nyelve · `words.rs` ékezetek, és nevek három nyelven · `names.rs` fájlnevek, ahol nincs index · `alike.rs` mi néz ki ugyanúgy · `shots.rs` a naptárhoz és a térképhez |
| `src/thumbs/` | `mod.rs` a `Loader` · `shared.rs` a linuxos asztalok tárolója · `store.rs` a sajátunk |
| `src/describing/` | `run.rs` végigmegy a képeken · `ask.rs`, `answer.rs` kérdés és válasz · `store.rs` az adatbázis · `goals.rs`, `inside.rs` hová kerül egy leírás · `translate.rs` fordítás · `series.rs` egy lendülettel készült képek · `labels.rs` címkék a válaszból · `geo.rs`, `geo_load.rs` helynevek · `digikam.rs` · `matrix.rs` modellek összehasonlítása |
| `src/ai/` | `server.rs` a modelleket futtató kiszolgálók, a bővítményeken át · `ollama.rs` elindítja és leállítja · `net.rs` milyen messze van egy cím |

### Az ablakok: `ui/`

| Fájl | Mi van benne |
|---|---|
| `main.slint` | a főablak a menüivel; itt áll össze az összes többi |
| `theme.slint`, `controls.slint`, `tr.slint` | színek, méretek és ikonok; gombok és mezők; szövegek, amelyeket a Rust mutat |
| `pane.slint`, `grid.slint`, `tree.slint`, `side.slint`, `filters.slint`, `drops.slint` | egy mappa az útvonalával; a csempék; a fa; az oldalsáv; a szűrők; helyek, amelyek átveszik, amit húznak |
| `settings_window.slint`, `settings_texts.slint` | amit az exocommon beállítás-ablaka tőlünk kap |
| `dialogs.slint` | a kis kérdések: egy sor szöveg, foglalt név, igen vagy nem, mappa kiválasztása |
| `names.slint`, `said.slint`, `about_scene.slint` | új nevek (`naming.rs`); egy bővítmény szövege (`foreign.rs`); a kép a névjegy tetején |
| az összes többi | egy-egy ablak vagy oldal, ugyanazzal a névvel, mint a fájlja a `src/app/` alatt |

### Minden más

| Mappa | Mi van benne |
|---|---|
| `plugins/` | bővítményenként egy mappa a `plugin.toml` fájllal. A `common/` a két AI-bővítmény közös része. Az `example-program` és az `example-library` kiindulásnak való, kikapcsolva a csomagokban is benne van |
| `lang/`, `tools/lang.py` | a fordítások, és az egyetlen lista, amelyből készülnek |
| `tools/` | `pack-*.sh`, `make-appimage.sh`, `make-mac-app.sh` a csomagok · `map-data.py` az egyszerű térkép · `ci-run.sh` a GitHubhoz |
| `build.rs` | Rust-kódot készít a `.slint` fájlokból |
| `docs/` | a használati útmutató és ezek az oldalak |

### A másik két projektben

| Hol | Mi van benne |
|---|---|
| ExoImageViewer, `crates/exoimage-core/` | `image_io/` képfájlok és adataik olvasása és írása · `filetypes.rs` melyik fájl kép · `small.rs` kis képek · `plugins/` bővítmények keresése és futtatása · `setup/` Ollama |
| exocommon | `src/settings.rs`, `ui/` a beállítás-ablak · `src/storage.rs`, `place/` a beállítások és az adatok helye · `skins/` · `src/tray.rs` az ikon az óra mellett · `slint-compiler/`, `slint-winit/` a Slint két része kis változtatásokkal |
