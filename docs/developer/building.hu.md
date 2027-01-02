# Fordítás friss rendszeren

Nyelvek: [English](building.en.md) · Magyar · [Deutsch](building.de.md) · Vissza: [Fejlesztőknek](hu.md)

Egy üres rendszertől a futó programig. Az 1-7. fejezet minden parancsa pontosan így futott le frissen telepített rendszereken (2027. január, 0.34.1 verzió, Rust 1.101). Hogy a kódban mi hol van, az [A forráskód](code.hu.md) oldalon áll.

**Tartalom:** [Mennyi kell hozzá](#mennyi-kell-hozzá) · [1. A csomagok](#1-a-csomagok) · [2. A források](#2-a-források) · [3. Fordítás](#3-fordítás) · [4. Indítás](#4-indítás) · [5. Tesztek](#5-tesztek) · [6. Csomagolás](#6-csomagolás) · [7. Windowsra](#7-windowsra) · [Más rendszerek](#más-rendszerek) · [Ha valami nem megy](#ha-valami-nem-megy)

## Mennyi kell hozzá

| | Idő | Lemez |
|---|---|---|
| a rendszer csomagjai | 1-3 perc | 2-3 GB |
| Rust | 15 másodperc | 1,5 GB |
| a három projekt | 5 másodperc | 0,1 GB |
| az első fordítás | 5 perc | 3,3 GB |
| a tesztek | 4 perc | 0,7 GB |
| a windowsos program | 5-6 perc | 2,5 GB |

Egy 16 szálas, 16 GB memóriás laptopon mérve; gyengébb gépen tovább tart. Egy módosítás után csak maga az ExoImageBrowser fordul újra, a könyvtárak nem. Hálózat csak az első alkalommal kell.

## 1. A csomagok

Csak a te rendszered része kell. Mindegyiknek az utolsó sora a friss stabil Rustot tölti le.

**Ubuntu 26.04**

```bash
sudo apt update
sudo apt install build-essential git rustup clang cmake nasm pkg-config qt6-base-dev qt6-base-private-dev qt6-svg-dev qt6-svg-plugins qt6-wayland libfontconfig-dev libwayland-dev libxkbcommon-dev zip
rustup default stable
```

**Fedora 44**

```bash
sudo dnf install gcc-c++ git rustup clang cmake nasm pkgconf-pkg-config qt6-qtbase-devel qt6-qtbase-private-devel qt6-qtsvg-devel qt6-qtwayland turbojpeg-devel fontconfig-devel wayland-devel libxkbcommon-devel zip
rustup-init -y && . ~/.cargo/env
```

**Arch Linux**

```bash
sudo pacman -Syu --needed base-devel git rustup clang cmake nasm pkgconf qt6-base qt6-svg qt6-wayland libjpeg-turbo
rustup default stable
```

| Csomag | Mihez kell |
|---|---|
| fordító, git, rustup | mindenhez |
| Qt 6 a (privát) fejlécfájljaival | ez rajzolja az ablakot |
| clang, cmake, nasm | a C és C++ nyelvű könyvtárakhoz, amelyek vele együtt fordulnak |
| libjpeg-turbo | a JPEG olvasásához. A 3-as verzió kell; az Ubuntuban 2.1 van, ezért ott a programba fordul bele |
| fontconfig, wayland, libxkbcommon | betűk, ablak és billentyűzet |
| zip | csak a csomagoláshoz |

## 2. A források

Három projektnek kell **egymás mellett** lennie: az `ExoImageViewer` kódja olvassa és írja a képeket, az `exocommon` pedig az, amit minden Exo program közösen használ (beállítások ablaka, skinek).

```bash
mkdir exo && cd exo
git clone https://github.com/JoeSz/ExoImageViewer.git
git clone https://github.com/JoeSz/exocommon.git
git clone https://github.com/JoeSz/ExoImageBrowser.git
cd ExoImageBrowser
```

Innentől minden parancsot az `ExoImageBrowser` mappában kell beírni.

## 3. Fordítás

**Fedora és Arch**

```bash
export QMAKE=/usr/bin/qmake6
cargo build --release
```

**Ubuntu**

```bash
export QMAKE=/usr/bin/qmake6 TURBOJPEG_SOURCE=vendor
cargo build --release --features bundled-jpeg
```

Az `export` csak ebben a terminálban érvényes; egy újban írd be megint.

## 4. Indítás

```bash
bash tools/pack-plugins.sh target/release target/release
target/release/exoimagebrowser ~/Pictures
```

Az első sor a program mellé teszi a bővítményeket. Nélküle is elindul a program, csak bővítmények nélkül.

Ha már használod az ExoImageBrowsert, adj saját mappát a beállításoknak és az indexnek annál, amelyiken dolgozol:

```bash
EXOIMAGEBROWSER_DATA=/tmp/trial target/release/exoimagebrowser ~/Pictures
```

## 5. Tesztek

```bash
cargo build --release -p example-program
QT_QPA_PLATFORM=offscreen cargo test --release --workspace
```

Ubuntun a második sor végére `--features bundled-jpeg` is kell. Az első sor a példabővítményt fordítja le, ezt az egyik teszt elindítja. A tesztekhez nem kell képernyő, és ablakot sem nyitnak. Hogy mit ellenőriznek: [Tesztelés](hu.md#tesztelés).

## 6. Csomagolás

```bash
bash tools/pack-linux.sh
```

Ebből lesz a `dist/linux/exoimagebrowser-VERZIÓ-linux-x86_64.tar.gz` (43 MB): a program, a bővítmények és a skinek egy mappában, amely bárhol lehet. Az így készült program olyan rendszeren fut, amely legalább olyan új, mint amelyiken készült.

## 7. Windowsra

A windowsos program **Linuxon** készül, itt Ubuntu 26.04-en. Magán a Windowson ugyanez megy a [WSL](https://learn.microsoft.com/windows/wsl/install) Ubuntujában. Előtte az 1. és a 2. fejezet kell, a 3. nem.

```bash
sudo apt install gcc-mingw-w64-x86-64 g++-mingw-w64-x86-64
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
bash tools/pack-windows.sh
```

Ebből lesz a `dist/windows/exoimagebrowser-VERZIÓ-windows-x86_64.zip` (43 MB). Windowson csomagold ki, és indítsd el az `exoimagebrowser.exe` fájlt; telepíteni semmit sem kell.

A közvetlenül Windowson, Linux nélkül végzett fordítást nem próbáltuk ki.

## Más rendszerek

A GitHub minden módosításnál lefordítja a programot Debian 13-on (ott készülnek a másoknak szánt csomagok, az AppImage is) és macOS-en. Minden lépés és csomag ott van a [.github/workflows/build.yml](../../.github/workflows/build.yml) fájlban.

## Ha valami nem megy

| Ezt látod | Ezt jelenti |
|---|---|
| `failed to read …/ExoImageViewer/crates/…/Cargo.toml` | a három projekt nem egymás mellett van (2. fejezet) |
| `Package 'libturbojpeg' has version '2.1.5', required version is '>= 3.0'` | a rendszer libjpeg-turbo csomagja túl régi: fordíts úgy, ahogy az Ubuntu részben áll (3. fejezet) |
| csomagoláskor `bsdtar: command not found` | hiányzik a `zip` |
| `Permission denied` egy `tools/` mappában lévő fájlnál | `bash` szóval az elején indítsd: `bash tools/pack-linux.sh` |
| ``linker `x86_64-w64-mingw32-gcc` not found`` | hiányzik a két MinGW csomag (7. fejezet) |
| `requires rustc 1.…` | régi a Rust: `rustup update` |
| a rendszer leállítja a `rustc`-t (`signal: 9`) | kevés a memória: `cargo build --release -j 4` |
| rögtön a letöltés után hibák az `exoimage-core` vagy az `exocommon` kódjában | a kettő közül az egyik azóta megváltozott. A programhoz tartozó állapotuk a `VIEWER` és a `COMMON` a [build.yml](../../.github/workflows/build.yml) fájlban: `git -C ../ExoImageViewer checkout COMMIT` |
| a programnak nincsenek bővítményei | a 4. fejezet első sora |
| `could not connect to display` | nincs képernyő, például SSH-n át. Próbához: `QT_QPA_PLATFORM=offscreen` a parancs elé |
