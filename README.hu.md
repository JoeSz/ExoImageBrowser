# ExoImageBrowser

[English](README.md)

Nézd át a fényképeidet, rendezd őket mappákba, dobd ki, ami nem kell. Linuxra, Windowsra és macOS-re; magában is működik, vagy együtt az
[ExoImageViewer](https://github.com/JoeSz/ExoImageViewer) képnézegetővel.

**Ez egy korai változat.** Magától semmit nem töröl a Kuka megkerülésével, és minden áthelyezés visszavonható, de a fontos fényképekről
legyen mentésed.

![A főablak: mappafa, képek, oldalsáv](docs/guide/pictures/main-hu.webp)

**Használati útmutató:** [Magyar](docs/guide/hu.md) · [English](docs/guide/en.md) · [Deutsch](docs/guide/de.md)

| Keresés és szűrők | Hasonló képek, az elforgatottak is | Gyors válogatás |
|---|---|---|
| ![Keresés a szűrőkkel](docs/guide/pictures/search-hu.webp) | ![Hasonló képek csoportokban](docs/guide/pictures/alike-hu.webp) | ![Gyors válogatás](docs/guide/pictures/sort-hu.webp) |

## Mit tud

- Mappafa a meghajtókkal; képek és egész mappák húzhatók rá, más programokból és más programokba is
- Rács, masonry, kitöltött sorok vagy lista; a kis képek a háttérben készülnek, előbb az, amit látsz
- JPEG, PNG, WebP, GIF, TIFF, HEIC, AVIF, JPEG XL, SVG, Photoshop, RAW; egy kép RAW és JPEG fájlja egy csempén
- **Videók** kis képpel és hosszal: Linuxon és macOS-en az `ffmpeg`-től (vagy az `ffmpegthumbnailer`-től, ez csak képet ad), Windowson magától a rendszertől; nélkülük videójelet kapnak
- **Gyors válogatás** (Ctrl+F3): egy kép nagyban, egy számbillentyű a tíz kedvenc mappa egyikébe küldi, és már jön a következő
- **Keresés** (Ctrl+F) a háttérben készülő indexben: szavak, címkék, dátum, hely, fényképező, csillag (`év:2024 hely:"Lake Balaton" -tag:macska`);
  a fájlneveket index nélküli mappákban is megtalálja, egy-két elütött betűvel is; szűrők darabszámokkal, és a photo-describe leírásai, ha használod
- **Cím, leírás, címkék, csillag, idő, hely, szerző** (Ctrl+I), egy vagy sok képre egyszerre, a képfájlba írva; a visszavonás a régieket hozza vissza
- **JPEG és HEIC képek tömörítése** a helyükön: a JPEG veszteségmentesen is, vagy mindkettő választott minőséggel (a JPEG a jpegli Rust-változatával), előbb egymás melletti próbával; az eredetik a Kukába kerülnek
- **Extra adatok törlése** (fényképező, hely, címkék), HEIC-ből is, a fájlokból vagy tiszta másolatba, és **minden mező szerkesztése**: EXIF, IPTC, XMP
- **Átnevezés mintával** (F2, ha több kép van kijelölve) és **mappákba rendezés dátum szerint**, mindkettő előnézettel
- **Hasonló képek** (Ctrl+F5): azonos fájlok, kisebb és elforgatott másolatok, sorozatfelvételek, csoportonként, elöl a legjobbal; te döntöd el, mi megy
- **AI-leírás** egész mappákhoz: cím, leírás, címkék, kategória, minőség és olvasható szöveg egy, a gépeden futó modelltől (Ollama, LM Studio, Lemonade; ha egyik sincs, egy kérdés után a program beállítja az Ollamát egy modellel), előre becsült idővel, a végén magyar vagy német fordítással, szerkeszthető szótárral; leállítható, és később onnan megy tovább. A helynevek a koordinátákból jönnek, az adatukat egy gomb tölti le egyszer a [GeoNames](https://www.geonames.org)-től (CC BY 4.0). Az adatbázis a photo-describe-é
- **Skinek**: más színek és ikonok mappából vagy zip fájlból (Beállítások → Megjelenés), ugyanaz a formátum, mint az ExoImageViewerben. Az alap ikonok színesek, Papirus-stílusúak, mint a nézőben; tizenhat skin jön a programmal (az ikonok licence mellettük van)
- **Összehasonlítás** (F8): két-négy kép egymás mellett, közös nagyítással
- **Titkosított képek** (`foto.jpg.age`): lakattal látszanak, a jelszóval pedig rendesen; csak a memóriában fejti vissza őket
- **Bővítmények** (Beállítások → Bővítmények): a helyi AI, az internetes AI (ki van kapcsolva, amíg be nem kapcsolod, és a saját kulcsoddal megy) és a titkosított képek külön-külön kikapcsolható pluginek
- **Két panel** (Ctrl+F4): két mappa egymás mellett, F5 átmásol, F6 áthelyez a másikba
- Másolás, áthelyezés, átnevezés, Kuka, vágólap; napló az utolsó 50 műveletről, a Ctrl+Z visszavonja őket
- Másik lemezre másolva ellenőriz, mielőtt az eredeti törlődne; foglalt névnél kérdez, a két képpel egymás mellett
- Jelölés (Q), ami a képpel megy; selejtek, amik egyszerre mennek a Kukába
- Nagy előnézet (F3); dupla kattintásra a nézőben nyílik a kép, onnan a Ctrl+Shift+B visszavisz hozzá
- **Parancssor**: a `--search` kiírja az indexben talált képeket, az `--open` az ablakban mutatja őket, az `--index-only` frissíti az indexet (lásd lent)
- Magyar, német, angol; világos és sötét

## Letöltés

A [kiadások oldalán](https://github.com/JoeSz/ExoImageBrowser/releases/latest):

| Rendszer | Fájl |
|---|---|
| Windows 10 / 11 | `exoimagebrowser-VERZIÓ-windows-x86_64.zip` |
| Linux, a rendszer Qt 6-ával | `exoimagebrowser-VERZIÓ-linux-x86_64.tar.gz` |
| Linux, minden egy fájlban | `exoimagebrowser-VERZIÓ-linux-x86_64.AppImage` |
| macOS (Apple / Intel) | `exoimagebrowser-VERZIÓ-macos-arm64.zip` / `…-x86_64.zip` |

- **Linux:** glibc 2.41 vagy újabb kell hozzá (Debian 13, Fedora 42, Ubuntu 25.04, Arch …); a `.tar.gz`-hez a Qt 6 is az SVG részével, és a libjpeg-turbo, az AppImage-ben ezek benne vannak.
- **Start menü:** semmit nem kell telepíteni. A Beállítások → Általános → „Integrálás a rendszerbe” gomb (vagy az `--integrate`) felveszi a programot a Start
  menübe, Linuxon a mappák „Megnyitás ezzel” listájába, Windowson a mappák menüjébe is; ugyanez a gomb ki is veszi. Waylanden a tálca ikonja is innen
  jön. Ha az AppImage helyére ugyanabban a mappában újabb kerül, a bejegyzés követi.
- **Windows, macOS:** a fájlok nincsenek aláírva. A rendszer az első indításkor rákérdezhet; a Smart App Control a Windowson megtagadhatja az
  indítást. A macOS-változat magától készül, még senki nem próbálta ki.

## Parancssor

```bash
exoimagebrowser --search kutya év:2024 hely:"Lake Balaton" -tag:tenger   # mint a keresőmezőben; minden szó egy feltétel
exoimagebrowser --search kutya --in ~/Képek/2024 --limit 20              # csak ebben a mappában és az almappáiban, legfeljebb 20
exoimagebrowser --search kutya --open                                    # az ablakban; ha már fut a program, akkor abban
exoimagebrowser --search kutya --null | xargs -0 cp -t /tmp/kutyak       # más programnak: csak az útvonalak, mind
exoimagebrowser --index-only                                             # végigmegy a figyelt mappákon, aztán kilép
exoimagebrowser --integrate                                              # felveszi a Start menübe; a --remove-integration kiveszi
```

Képernyőre legfeljebb 50 képet ír ki, a leírásukkal együtt (`--limit 0`: mind). A kilépési kód 0, ha van találat, 1, ha nincs, 2 hiba esetén.
Windowson a `cmd` és a PowerShell nem várja meg az ablakos programokat: `start /wait` vagy `| more` segít.

## Fordítás

A két program közös kódja a néző projektjében van, ezért a két mappának egymás mellett kell lennie:

```bash
git clone https://github.com/JoeSz/ExoImageViewer.git
git clone https://github.com/JoeSz/ExoImageBrowser.git
cd ExoImageBrowser
cargo build --release
```

Mi kell még hozzá: lásd az [angol leírást](README.md#building).

## Licenc

GPL-3.0-or-later ([LICENSE](LICENSE)). A kész programban benne van a [zenjpeg](https://github.com/imazen/zenjpeg), amely AGPL-3.0 alatt áll; a két licenc ezt
megengedi (mindkettő 13. pontja), és arra a részre az AGPL feltételei érvényesek.
