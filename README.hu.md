# ExoImageBrowser

[English](README.md) · Magyar · [Deutsch](README.de.md)

![A főablak: mappafa, képek, oldalsáv](docs/guide/pictures/main-hu.webp)

Nézd át a fényképeidet, rendezd őket mappákba, találd meg őket újra, dobd ki, ami nem kell. Linuxra, Windowsra és macOS-re, telepítés
nélkül. Magában is működik, vagy együtt az [ExoImageViewer](https://github.com/JoeSz/ExoImageViewer) képnézegetővel.

### [📖 Használati útmutató](docs/guide/hu.md) · [🛠 Fejlesztőknek](docs/developer/hu.md) · [🔨 Fordítás](docs/developer/building.hu.md) · [⬇ Letöltés](#letöltés)

- **Gyors.** Rustban készült, nincs benne böngészőmotor. A kis képek a háttérben készülnek, és előbb az jön, amit látsz.
- **Óvatos.** A Kuka nélkül semmit nem töröl, csak ha te kéred; a **Ctrl+Z** az utolsó 50 műveletet visszavonja, és a másolatot ellenőrzi, mielőtt az eredeti eltűnne.
- **Megtalálja.** Szavakra, címkékre, dátumra, helyre, fényképezőre és csillagra keres, egy-két elütött betűvel is. És megtalálja a hasonló képeket, az elforgatott másolatokat is.
- **A képeid nálad maradnak.** Az AI a saját gépeden fut. Semmi nem megy az internetre, amíg be nem kapcsolod.
- **Szabad és nyílt forrású.** GPL-3.0, nincs reklám, nincs fiók, nincs adatgyűjtés. Magyarul, németül és angolul.

**Ez egy korai változat.** A fontos fényképekről legyen mentésed.

## Hogyan néz ki

| Egy billentyű a mappájába küldi a képet | Hasonló képek, elöl a legjobbal |
|---|---|
| ![Gyors válogatás](docs/guide/pictures/sort-hu.webp) | ![Hasonló képek csoportokban](docs/guide/pictures/alike-hu.webp) |
| **Keresés, szűrőkkel és darabszámokkal** | **Összehasonlítás közös nagyítással** |
| ![Keresés a szűrőkkel](docs/guide/pictures/search-hu.webp) | ![Két kép egymás mellett](docs/guide/pictures/compare-hu.webp) |
| **Leírás egy modelltől, a saját gépeden** | **Tizenhét skin** |
| ![Az AI-leírás ablaka](docs/guide/pictures/ai-hu.webp) | ![A skinek oldala](docs/guide/pictures/appearance-hu.webp) |

## Mit tud

A címek a [használati útmutató](docs/guide/hu.md) részletes leírásához visznek.

| | |
|---|---|
| **[Nézegetés](docs/guide/hu.md#az-ablak)** | Mappafa a meghajtókkal; rács, oszlopok, kitöltött sorok vagy lista; nagy előnézet; JPEG, PNG, WebP, GIF, TIFF, HEIC, AVIF, JPEG XL, SVG, Photoshop, Krita, OpenRaster, GIMP, RAW (a JPEG párjával egy képként), videók a hosszukkal |
| **[Áthelyezés](docs/guide/hu.md#képek-áthelyezése-húzással)** | Képek és egész mappák húzása, más programokból és más programokba is; [két mappa egymás mellett](docs/guide/hu.md#két-mappa-egymás-mellett); napló, amely mindent visszavon |
| **[Gyors válogatás](docs/guide/hu.md#gyors-válogatás)** | Egy kép nagyban, tíz kedvenc mappához egy-egy billentyű, és már jön a következő |
| **[Keresés és szűrők](docs/guide/hu.md#keresés-és-szűrők)** | `év:2024 hely:"Lake Balaton" -tag:macska`, vagy ugyanez kattintással; az index a háttérben készül |
| **[Hasonló képek](docs/guide/hu.md#hasonló-képek-és-összehasonlítás)** | Azonos fájlok, kisebb és elforgatott másolatok, sorozatfelvételek; két-négy kép egymás mellett |
| **[Naptár](docs/guide/hu.md#naptár)** és **[térkép](docs/guide/hu.md#térkép)** | Mikor és hol készültek a képek; a térkép internet nélkül is működik, az OpenStreetMap bekapcsolható |
| **[Cím, címkék, idő, hely](docs/guide/hu.md#cím-címkék-idő-hely)** | A képfájlba írva, egy vagy sok képre egyszerre; az EXIF, az IPTC és az XMP minden mezője; átnevezés mintával, mappákba rendezés dátum szerint |
| **[Kisebb fájlok, extra adatok nélkül](docs/guide/hu.md#kisebb-fájlok-extra-adatok-nélkül)** | JPEG veszteség nélkül, JPEG és HEIC választott minőséggel; a hely vagy minden adat törlése, tiszta másolatba is |
| **[AI-leírás](docs/guide/hu.md#ai-leírás)** | Cím, leírás, címkék és a képen olvasható szöveg egész mappákhoz, magyar vagy német fordítással; Ollamával, LM Studióval vagy Lemonade-del |
| **[Titkosított képek](docs/guide/hu.md#titkosított-képek)** | A `foto.jpg.age` lakat mögött; a jelszavával megnyitva olyan kép, mint a többi, csak a memóriában visszafejtve |
| **[Bővítmények](docs/guide/hu.md#bővítmények)** | Ami nem kell mindenkinek, egyenként kikapcsolható |
| **[Megjelenés](docs/guide/hu.md#megjelenés)** és **[beállítások](docs/guide/hu.md#a-beállítások-oldalanként)** | Világos, sötét, skinek; minden más oldalanként |
| **[Parancssor](docs/guide/hu.md#parancssor)** | Keresés ablak nélkül, szkriptekhez és időzítőkhöz |

## Letöltés

A [kiadások oldalán](https://github.com/JoeSz/ExoImageBrowser/releases/latest):

| Rendszer | Fájl |
|---|---|
| Windows 10 / 11 | `exoimagebrowser-VERZIÓ-windows-x86_64.zip` |
| Linux, a rendszer Qt 6-ával | `exoimagebrowser-VERZIÓ-linux-x86_64.tar.gz` |
| Linux, minden egy fájlban | `exoimagebrowser-VERZIÓ-linux-x86_64.AppImage` |
| macOS (Apple / Intel) | `exoimagebrowser-VERZIÓ-macos-arm64.zip` / `…-x86_64.zip` |

Csomagold ki, és indítsd el. Ha a programot máshová viszed, a `plugins` mappát is vidd vele, Linuxon pedig az `exoimagebrowser.app` fájlt is: a mellette lévő kis `exoimagebrowser` csak elindítja, és ha nem sikerül, egy ablakban kiírja, mi hiányzik.

- **Linux:** glibc 2.41 vagy újabb kell hozzá (Debian 13, Fedora 42, Ubuntu 25.04, Arch …); a `.tar.gz`-hez a Qt 6 is az SVG részével, és a libjpeg-turbo, az AppImage-ben ezek benne vannak.
- **Start menü:** a Beállítások → Általános → „Integrálás a rendszerbe” gomb felveszi oda a programot, és ki is veszi. Ha az AppImage helyére ugyanabban a mappában újabb kerül, a bejegyzés megmarad.
- **Windows, macOS:** a fájlok nincsenek aláírva. A rendszer az első indításkor rákérdezhet; a Smart App Control a Windowson megtagadhatja az indítást. A macOS-változat magától készül, még senki nem próbálta ki.

## Licenc

GPL-3.0-or-later ([LICENSE](LICENSE)). A kész programban benne van a [zenjpeg](https://github.com/imazen/zenjpeg), amely AGPL-3.0 alatt áll; a két licenc ezt
megengedi (mindkettő 13. pontja), és arra a részre az AGPL feltételei érvényesek. A helynevek a [GeoNamestől](https://www.geonames.org) jönnek
(CC BY 4.0), az egyszerű térkép a [Natural Earth](https://www.naturalearthdata.com) adataiból (közkincs), az internetes pedig, ha bekapcsolod, az
[OpenStreetMaptől](https://www.openstreetmap.org/copyright) (© OpenStreetMap közreműködők, ODbL). Az ikonok licencei a skinek mellett vannak.
