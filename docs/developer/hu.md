# ExoImageBrowser: fejlesztőknek

Nyelvek: [English](en.md) · Magyar · [Deutsch](de.md)

Hogyan épül fel a program, hogyan fordítod és teszteled, és hogyan teszel hozzá valamit: egy nyelvet, egy skint, egy bővítményt, vagy magán a programon változtatsz.
Hogy a program mit tud, azt a [használati útmutató](../guide/hu.md) írja le.

| Ezt szeretném … | Itt olvasd |
|---|---|
| … más színeket és ikonokat | [Skinek](#skinek) (programozás nélkül) |
| … lefordítani a saját nyelvemre | [Szövegek és nyelvek](#szövegek-és-nyelvek) |
| … bővítményt írni | [Az első bővítmény](#az-első-bővítmény) |
| … tudni, hogyan működnek a program saját bővítményei | [Bővítmények](#bővítmények) |
| … lefordítani a programot | [Fordítás](#fordítás), vagy lépésről lépésre, rendszerenként: [Fordítás friss rendszeren](building.hu.md) |
| … eligazodni a kódban | [A forráskód](code.hu.md) |
| … megváltoztatni magát a programot | [Változtatás a programon](#változtatás-a-programon) |
| … hibát jelenteni | [Hibák és javaslatok](#hibák-és-javaslatok) |

## A részei

A program Rustban készült, az ablakai [Slintben](https://slint.dev). Linuxon a Qt rajzolja őket, Windowson és macOS-en maga a Slint. A képfájlok olvasása, a kis képek és a bővítmények futtatása ugyanaz a kód, mint az [ExoImageViewerben](https://github.com/JoeSz/ExoImageViewer): az `exoimage-core` csomag, amely a néző projektjében van.

```mermaid
flowchart LR
    ui["ui/*.slint<br>az ablakok"] <--> app["src/app/<br>összeköti az ablakot és a munkát"]
    app --> work["src/<br>a munka, ablak nélkül"]
    work --> core["exoimage-core (a nézőé)<br>képfájlok, adatok, bővítmények"]
    work <-->|JSON sorok és<br>közös memória| plugins["plugins/<br>külön programok"]
    work <--> index[("index.db")]
```

| Mappa | Mi van benne |
|---|---|
| `ui/` | az ablakok; a `main.slint` a fő, a `theme.slint`-ben a színek és az ikonok, a `tr.slint`-ben a Rustból használt szövegek vannak. A betűméret `Look.size`, `.small` vagy `.large`, sosem egy szám, és aminek szövege van, annak a magassága `Look.by`-jal szorozva áll ott, mert a méret állítható. A menük és a rövid üzenetek az exocommonból jönnek |
| `src/app/` | mi történik, ha rákattintasz valamire: ablakonként vagy panelenként egy fájl |
| `src/index/` | az index: a képek gyűjtése a háttérben, a keresőmező nyelve (`query.rs`), a hasonló képek (`alike.rs`) |
| `src/ops/` | másolás, áthelyezés, átnevezés, a Kuka, és a napló, amely mindezt visszavonja |
| `src/thumbs/` | a kis képek tárolói |
| `src/describing/` | AI-leírás egész mappákhoz: maga a futás, a fordítás, a helynevek, a digiKam |
| `src/ai/` | az út az AI bővítményeihez |
| `src/` | minden más, témánként egy fájl: `dirs.rs` a mappák, `layout.rs` hol vannak a képek, `pick.rs` a kijelölés, `command.rs` a parancssor … Minden fájl első sorai megmondják, mire való. |
| `src/starter.rs`, `src/entry.rs` | Linux: a kis program, amelyikre rákattintasz. Betölti az igazit (`exoimagebrowser.app`, egy könyvtár), és ha nem sikerül, egy ablakban kiírja, mi a baj. Maga a program az `entry.rs`-ben kezdődik |
| `plugins/` | a programmal jövő bővítmények |
| `src/keeps.rs` | a beállítások és az adatok két helye: a program minden saját fájlja itt van felsorolva, és csak itt. Magát a munkát (áthelyezés, választás, a **Tárolás** oldal) az exocommon végzi |
| `lang/` | a fordítások. (Az összes Exo program skinjei az [exocommon](https://github.com/JoeSz/exocommon) `skins/` mappájában vannak.) |
| `docs/` | a használati útmutató és ezek az oldalak |
| `tools/` | a csomagokat és a fordításokat készítő szkriptek |

Minden fájl, a típusok, a szálak, és hogy egy módosítást hol érdemes elkezdeni: **[A forráskód](code.hu.md)**.

### Hogyan kerülnek a képek a képernyőre

1. A `src/dirs.rs` beolvassa a mappát, a `src/layout.rs` megmondja, melyik csempe hol van.
2. A `src/thumbs/` adja a kis képet: a memóriából, a lemezen lévő tárolóból, vagy néhány szál újat készít. Előbb az jön, ami látszik. Linuxon a tároló ugyanaz, amelyet a Dolphin és más programok is használnak.
3. A `src/app/grid.rs` csak a látható csempéket tartja meg, így egy ötvenezer képes mappa ugyanolyan gyors, mint egy ötvenes.

**Az ablak szálán semmi lassú nem fut.** A munka külön szálra megy, és a híreit (`News` a `src/app/work.rs`-ben) küldi vissza az ablaknak.

### Hogyan mozognak a fájlok

A `src/ops/plan.rs` előbb megmondja, mi történne, és mi áll az útban. A `run.rs` elvégzi, a `journal.rs` felírja, hogyan lehet visszavonni. Másik lemezre másolva a másolatot visszaolvassa és összeveti, mielőtt az eredeti eltűnne. A Kuka nélkül semmit nem töröl, csak ha te kéred.

## Fordítás

A rövid változat Arch Linuxra. Ubuntu, Fedora és a windowsos program, idővel, mérettel és a szokásos hibákkal: **[Fordítás friss rendszeren](building.hu.md)**.

Friss stabil Rust kell hozzá ([rustup](https://rustup.rs)). Linuxon a Qt 6 is a fejlécfájljaival, egy C++ fordító, clang, cmake, nasm és libjpeg-turbo. A három projektnek egymás mellett kell lennie.

```bash
sudo pacman -Syu --needed base-devel git rustup clang cmake nasm pkgconf qt6-base qt6-svg qt6-wayland libjpeg-turbo
rustup default stable
git clone https://github.com/JoeSz/ExoImageViewer.git
git clone https://github.com/JoeSz/exocommon.git
git clone https://github.com/JoeSz/ExoImageBrowser.git
cd ExoImageBrowser
QMAKE=/usr/bin/qmake6 cargo build --release
bash tools/pack-linux.sh     # dist/linux/…tar.gz: a program a bővítményeivel és a skinekkel, indításra készen
```

Debian 13 és macOS: minden lépés ott van a [.github/workflows/build.yml](../../.github/workflows/build.yml) fájlban, a csomagok nevével együtt. A `VIEWER` és a `COMMON` ebben a fájlban az ExoImageViewernek és az exocommonnak (az összes Exo program közös beállítás-ablaka és skinjei) az az állapota, amelyik ehhez tartozik. A windowsos program Linuxon is lefordul, a `--target x86_64-pc-windows-gnu` kapcsolóval.

A csak lefordított, össze nem csomagolt program nem találja meg a bővítményeit: ezeknek mellette, a `plugins/NÉV` mappában a helyük, mindegyiknek a saját `plugin.toml` fájljával. A `bash tools/pack-plugins.sh target/release MAPPA` odateszi őket.

## Tesztelés

```bash
cargo build -p local-ai -p cloud-ai -p ollama-setup -p encrypted-pictures -p calendar -p map -p layered-pictures -p example-program -p example-library   # a tesztek elindítják őket
QT_QPA_PLATFORM=offscreen cargo test --workspace                            # minden teszt
cargo test --lib journal                                                    # csak amelyik nevében ez a szó van
cargo fmt
```

- A tesztek annak a fájlnak a végén vannak, amelyikhez tartoznak; amelyik egérrel és billentyűkkel, felhasználóként használja az ablakot, az a `src/app/tests.rs`-ben. Képernyő nem kell hozzájuk.
- A képeket futás közben rajzolják maguknak. A kiszolgálókat utánozzák: egyik tesztnek sem kell internet vagy igazi modell.
- Az `EXOIMAGEBROWSER_DATA=MAPPA` változóval a program más beállításokat használ, mint a tieid, a hozzájuk tartozó indexszel, bővítményekkel és skinekkel együtt. Használd mindig, amikor kipróbálsz valamit.

## Szövegek és nyelvek

A programban a szöveg angol: `@tr("Quick sorting")` a `.slint` fájlokban. Minden fordítás egy helyen van, a `tools/lang.py`-ban, szövegenként egy sor: angol, magyar, német. Ez írja meg a `lang/` fájljait, és megmondja, mi hiányzik:

```bash
python tools/lang.py
```

**Egy szöveg javítása:** írd át ott a sorát, és futtasd a szkriptet.

**Új nyelv**, például a francia:

1. Adj egy oszlopot a `tools/lang.py` soraihoz, és a kódját oda, ahol a `("hu", "de")` áll. Ami hiányzik, az angol marad.
2. Vedd fel a nyelvet a `src/app/options.rs` névlistájába (`spoken`) és `LANGUAGES` listájába, a kódját pedig a `src/app/mod.rs` `language` függvényébe.
3. A keresőmező szavai (`year:`, `tag:` …) a `src/index/query.rs`-ben vannak; az angolok mindig működnek.
4. A használati útmutató: másold a `docs/guide/en.md` fájlt `fr.md` néven, és fordítsd le. Ez később is ráér.
5. A bővítmények maguk mondják meg a nevüket: `names` és `labels` a `plugin.toml` fájljaikban.

Egy gomb németül vagy magyarul könnyen kétszer olyan hosszú, mint angolul, ezért nézd végig egyszer az ablakokat a te nyelveden.

## Skinek

A skin egy mappa vagy egy zip fájl színekkel, és ha akarod, ikonokkal. A formátuma ugyanaz az ExoImageViewerben, az ExoImageBrowserben és az ExoMotionben, egy skin mindegyikben működik: **[Skin készítése](https://github.com/JoeSz/ExoImageViewer/blob/main/docs/skins.md)**.

A program 33 ikonjának a neve az `ICONS` listában van, a `src/app/skins.rs`-ben, mellette (`ALSO`) az, ahogyan a Linux ikonkészletei hívják őket. A program saját ikonjai az `ui/icons/color` mappában vannak.

![A skinek oldala](../guide/pictures/appearance-hu.webp)

## Bővítmények

A bővítmény egy külön program egy mappában, egy `plugin.toml` fájllal. A böngésző elindítja, a bemenetére írja a feladatot, soronként egy JSON objektumot, és a kimenetéről olvassa a választ. A nagy dolgok, például a képek, olyan memóriában vannak, amelyet mindketten látnak. Az üzenetek és a `plugin.toml` ugyanazok, mint a nézőben: **[Bővítmény készítése](https://github.com/JoeSz/ExoImageViewer/blob/main/docs/plugins.md)**.

**Ami itt más:** a néző minden bővítmény műveleteit felveszi a menüjébe. Az ExoImageBrowserben mások bővítményeinek műveletei a kép menüjében, a **Bővítmények** alatt vannak. A saját hat bővítményét viszont meghatározott helyeken hívja meg:

| Bővítmény | Feladat | Hol használja |
|---|---|---|
| `local-ai`, `cloud-ai` | `models`: egy kiszolgáló modelljeinek listája | a leírás ablaka, a modellek összehasonlítása |
| | `ask`: egy kérdés, képpel vagy anélkül; a válasz darabokban jön | leírás, fordítás, összehasonlítás |
| `local-ai` | `ollama`: elindítja az Ollamát, és addig tartja, amíg a feladatot vissza nem vonják | amikor modell kell |
| `cloud-ai` | `key`, `has-key`: egy szolgáltatás kulcsa a rendszer jelszótárában | a bővítmények oldala |
| `ollama-setup` | `set-up`, `load`, `remove`: az Ollama és a modelljei | a kérdés a leírás ablakában és a beállításokban |
| `encrypted-pictures` | `open`: közös memóriába fejt vissza egy fájlt; `seal`: ugyanazzal a jelszóval titkosítja, ami ott van | mindenhol, ahol egy képet olvas vagy ír a program (`src/sealed.rs`) |
| `layered-pictures` | `picture`: egy Photoshop-, Krita-, OpenRaster- vagy GIMP-fájl kész képe, közös memóriában | kis képek, előnézet, összehasonlítás, index |
| `calendar` | `days`: melyik napon vagy hónapban hány kép készült, és melyik a legjobb | a naptár |
| `map` | `draw`: bármelyik hely térképe, bármekkora méretben, képként | a térkép |

Az egyes feladatok beállításai és válaszai a forrásuk elején vannak: [`plugins/common/work.rs`](../../plugins/common/work.rs), [`plugins/ollama-setup/main.rs`](../../plugins/ollama-setup/main.rs), [`plugins/encrypted-pictures/main.rs`](../../plugins/encrypted-pictures/main.rs). Például így kérdezi meg egy Ollama modelljeit:

```json
{"type":"run","action":"models","settings":{"server":"http://127.0.0.1:11434","kind":"ollama","farthest":"here"}}
```

És a válasz:

```json
{"type":"data","data":[{"name":"qwen3.5:9b","sees":true,"cloud":""}]}
{"type":"done"}
```

![A bővítmények oldala](../guide/pictures/extensions-hu.webp)

### Az első bővítmény

Bővítményt bármilyen nyelven lehet írni. Ez Pythonban van, Linuxra és macOS-re, és megmondja, mekkora egy kép.

1. **Beállítások → Bővítmények → Mások bővítményei → Mappa megnyitása.** Hozz létre itt egy `picture-size` mappát.
2. Tegyél bele egy `plugin.toml` fájlt:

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

3. Mellé pedig a `picture-size` programot:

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

4. Nyisd meg újra a beállításokat, és kapcsold be. Utána tartsd nyomva a jobb egérgombot egy képen: **Bővítmények → Size of the picture**. Ha több kép van kijelölve, mindegyik mérete egy ablakban jelenik meg.

A [plugins/example-program](../../plugins/example-program) és a [plugins/example-library](../../plugins/example-library) mappa többet is megmutat, és jó kiindulás. Mindegyik egyetlen forrásfájl a `plugin.toml` fájljával:

| | `example-program` | `example-library` |
|---|---|---|
| Mi ez | önálló program | könyvtár, amelyet a böngésző betölt |
| Ha összeomlik | csak ez a művelet nem sikerül | a böngésző is bezárul |
| **Fekete-fehér** | kép jön vissza: új fájl lesz belőle | ugyanaz |
| **Méret és fényesség** | szöveg jön vissza | ugyanaz |
| **A fájl mérete** | csak a fájl neve kell hozzá (`input = "path"`) | – |
| **Tíz másodperc semmi** | hogyan állítható le valami hosszú | ugyanaz |

```bash
cargo build --release -p example-program      # target/release/example-program
rustc --edition 2021 -O --crate-type cdylib -o example-library.so plugins/example-library/main.rs
```

A projekt mappájában fordítsd le őket, majd tedd mindegyiket a `plugin.toml` fájljával együtt egy saját mappába, ahogy fent. (A könyvtár vége Windowson `.dll`, macOS-en `.dylib`; a program Windowson `.exe`.)

A programmal is együtt jönnek, a forráskódjukkal, a mellette lévő `plugins` mappában, és ott vannak a **Bővítmények** oldalon, kikapcsolva: a kipróbálásukhoz semmit sem kell fordítani. A bővítmény neve alatt az első művelete `label` szövege áll; a példákban van erre egy külön, amelyik egyik menüben sincs benne (`output = "data"`). Ha módosítanád az egyiket, a mappáját **más néven** másold a saját bővítményeid mappájába. Mindkettőt a `the_examples_work` teszteli a `src/ops/action.rs`-ben.

Minden üzenet leírása az ExoImageViewer [Bővítmény írása](https://github.com/JoeSz/ExoImageViewer/blob/main/docs/plugins.hu.md) oldalán van, és a legtöbb bővítmény mindkét programban működik. Ami itt más:

- Az `output = "image"` eredménye új fájl lesz az eredeti mellett, a `label` nevével: `IMG_1 - Negatív.jpg`.
- Az `input = "selection"` az egész képet kapja: itt a képen belül nem lehet kijelölni.
- Az `input = "marked"`, az `output = "data"` és a modellt igénylő (`needs`) műveletek nem kerülnek a menübe.
- Több kijelölt képnél a műveletet képenként hívja meg, egymás után.

**A program új, saját bővítményéhez** kell a mappája a `plugins/` alatt, egy sor a `Cargo.toml` `[workspace]` részében, és a neve a `src/plugins.rs`-ben; ott áll az is, hogy magától be van-e kapcsolva. A `Cargo.toml` fájljában a `build = "../build.rs"` sortól a Windows megmutatja, mi ez a fájl (név, verzió, licenc). A szabály: ami nem kell mindenkinek, vagy csak ritkán, az bővítmény; ami az internetre megy, az mindig az, és ki van kapcsolva. (A térképnek erre saját kapcsolója van: csak az OpenStreetMap négyzeteit tölti le, és csak akkor, ha a felhasználó bekapcsolta.)

**Az egyszerű térkép** a `plugins/map/world.map`, ezt a [`tools/map-data.py`](../../tools/map-data.py) készíti a [Natural Earth](https://www.naturalearthdata.com) adataiból (közkincs). A négyzetekhez más kiszolgáló is megadható a `settings.json`-ban, `map_tiles` néven; előbb nézd meg a felhasználási feltételeit.

A programból egyedül a `cloud-ai` tud képet küldeni az internetre, a `local-ai` pedig minden címet visszautasít, amely a saját hálózaton kívül van.

## Változtatás a programon

- **Egy téma, egy fájl.** A munka nem ismeri az ablakokat (`src/`), az ablakok nem végzik el a munkát (`src/app/`, `ui/`). Így a legtöbb dolog ablak nélkül is tesztelhető.
- **A megjegyzések azt mondják meg, miért**, angolul és egyszerű szavakkal. Azt, hogy mit, a kód mondja meg.
- **Nincs új függőség ok nélkül.** A `Cargo.toml` minden sora megmondja, mire való.
- **Ami a felhasználóé, nem veszhet el.** A fájlok minden változása visszavonható, vagy a Kukán megy át, és amit valaki kézzel írt, azt modell nem írja felül.
- **A képek a gépen maradnak.** Semmi nem megy az internetre, amíg a felhasználó be nem kapcsolta, és ami titkosított, az nem kerül titkosítás nélkül a lemezre. Olyan változtatást, amely ezen módosítana, nem veszünk át.
- A közös kód változása előbb az ExoImageViewerbe való.

## Kiadások

A verzió a `Cargo.toml`-ban áll. Egy ugyanilyen számú címke (`v0.21.0`) indítja a fordítást a GitHubon: előbb a tesztek, aztán a csomagok Linuxra, Windowsra és macOS-re, a végén a kiadás az ellenőrzőösszegekkel. Ha a GitHubnak nincs szabad Mac gépe, a kiadás anélkül a csomag nélkül jelenik meg.

## Hibák és javaslatok

Írj az [issues](https://github.com/JoeSz/ExoImageBrowser/issues) oldalra: mit csináltál, mit vártál, és mi történt helyette. A verziót az **F1** írja ki. Ha egy bizonyos fájllal van baj, az segít a legtöbbet, ha megkapjuk; előbb nézd meg, nincs-e benne valami személyes.

Nagyobb változtatás előtt kérdezz ott, mielőtt munkát teszel bele. A licenc GPL-3.0-or-later; amit hozzáadsz, ugyanez alá kerül.
