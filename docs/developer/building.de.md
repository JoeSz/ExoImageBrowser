# Bauen auf einem frischen System

Sprachen: [English](building.en.md) · [Magyar](building.hu.md) · Deutsch · Zurück: [Für Entwickler](de.md)

Vom leeren System bis zum laufenden Programm. Jeder Befehl der Kapitel 1 bis 7 lief genau so auf frisch eingerichteten Systemen (Januar 2027, Version 0.34.1, Rust 1.101). Was im Code wo liegt, steht in [Der Quellcode](code.de.md).

**Inhalt:** [Was Sie brauchen](#was-sie-brauchen) · [1. Die Pakete](#1-die-pakete) · [2. Die Quellen](#2-die-quellen) · [3. Bauen](#3-bauen) · [4. Starten](#4-starten) · [5. Testen](#5-testen) · [6. Packen](#6-packen) · [7. Für Windows](#7-für-windows) · [Andere Systeme](#andere-systeme) · [Wenn etwas nicht klappt](#wenn-etwas-nicht-klappt)

## Was Sie brauchen

| | Zeit | Speicherplatz |
|---|---|---|
| die Pakete des Systems | 1 bis 3 Minuten | 2 bis 3 GB |
| Rust | 15 Sekunden | 1,5 GB |
| die drei Projekte | 5 Sekunden | 0,1 GB |
| das erste Bauen | 5 Minuten | 3,3 GB |
| die Tests | 4 Minuten | 0,7 GB |
| das Programm für Windows | 5 bis 6 Minuten | 2,5 GB |

Gemessen auf einem Laptop mit 16 Threads und 16 GB Arbeitsspeicher; mit weniger dauert es länger. Nach einer Änderung wird nur ExoImageBrowser selbst neu gebaut, nicht die Bibliotheken. Das Netz wird nur beim ersten Mal gebraucht.

## 1. Die Pakete

Nur der Teil für Ihr System. Die letzte Zeile holt jeweils das aktuelle stabile Rust.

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

| Paket | Wofür |
|---|---|
| Compiler, git, rustup | alles |
| Qt 6 mit seinen (privaten) Header-Dateien | zeichnet das Fenster |
| clang, cmake, nasm | Bibliotheken in C und C++, die mitgebaut werden |
| libjpeg-turbo | liest JPEG. Version 3 ist nötig; Ubuntu hat 2.1, deshalb wird sie dort eingebaut |
| fontconfig, wayland, libxkbcommon | Schrift, Fenster und Tastatur |
| zip | nur zum Packen |

## 2. Die Quellen

Drei Projekte müssen **nebeneinander** liegen: `ExoImageViewer` enthält den Code, der Bilder liest und schreibt, `exocommon` das, was alle Exo-Programme gemeinsam haben (Einstellungsfenster, Skins).

```bash
mkdir exo && cd exo
git clone https://github.com/JoeSz/ExoImageViewer.git
git clone https://github.com/JoeSz/exocommon.git
git clone https://github.com/JoeSz/ExoImageBrowser.git
cd ExoImageBrowser
```

Alles Weitere geben Sie im Ordner `ExoImageBrowser` ein.

## 3. Bauen

**Fedora und Arch**

```bash
export QMAKE=/usr/bin/qmake6
cargo build --release
```

**Ubuntu**

```bash
export QMAKE=/usr/bin/qmake6 TURBOJPEG_SOURCE=vendor
cargo build --release --features bundled-jpeg
```

Das `export` gilt nur für dieses Terminal; in einem neuen geben Sie es noch einmal ein.

## 4. Starten

```bash
bash tools/pack-plugins.sh target/release target/release
target/release/exoimagebrowser ~/Pictures
```

Die erste Zeile legt die Erweiterungen neben das Programm. Ohne sie läuft das Programm auch, hat aber keine Erweiterungen.

Wenn Sie ExoImageBrowser schon benutzen, geben Sie dem Programm, an dem Sie arbeiten, einen eigenen Ordner für Einstellungen und Index:

```bash
EXOIMAGEBROWSER_DATA=/tmp/trial target/release/exoimagebrowser ~/Pictures
```

## 5. Testen

```bash
cargo build --release -p example-program
QT_QPA_PLATFORM=offscreen cargo test --release --workspace
```

Unter Ubuntu gehört `--features bundled-jpeg` ans Ende der zweiten Zeile. Die erste Zeile baut die Beispiel-Erweiterung, die einer der Tests startet. Die Tests brauchen keinen Bildschirm und öffnen kein Fenster. Was sie prüfen: [Testen](de.md#testen).

## 6. Packen

```bash
bash tools/pack-linux.sh
```

Ergibt `dist/linux/exoimagebrowser-VERSION-linux-x86_64.tar.gz` (43 MB): Programm, Erweiterungen und Skins in einem Ordner, der überall liegen kann. Ein so gebautes Programm läuft auf Systemen, die mindestens so neu sind wie das, auf dem es gebaut wurde.

## 7. Für Windows

Das Programm für Windows wird **unter Linux** gebaut, hier unter Ubuntu 26.04. Unter Windows selbst geht dasselbe im Ubuntu der [WSL](https://learn.microsoft.com/windows/wsl/install). Davor kommen die Kapitel 1 und 2, Kapitel 3 ist nicht nötig.

```bash
sudo apt install gcc-mingw-w64-x86-64 g++-mingw-w64-x86-64
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
bash tools/pack-windows.sh
```

Ergibt `dist/windows/exoimagebrowser-VERSION-windows-x86_64.zip` (43 MB). Entpacken Sie es unter Windows und starten Sie `exoimagebrowser.exe`; installiert werden muss nichts.

Das Bauen direkt unter Windows, ohne Linux, wurde nicht ausprobiert.

## Andere Systeme

GitHub baut bei jeder Änderung unter Debian 13 (dort entstehen die Pakete für andere, auch das AppImage) und macOS. Alle Schritte und Pakete stehen in [.github/workflows/build.yml](../../.github/workflows/build.yml).

## Wenn etwas nicht klappt

| Sie sehen | Das bedeutet |
|---|---|
| `failed to read …/ExoImageViewer/crates/…/Cargo.toml` | die drei Projekte liegen nicht nebeneinander (Kapitel 2) |
| `Package 'libturbojpeg' has version '2.1.5', required version is '>= 3.0'` | das libjpeg-turbo des Systems ist zu alt: Bauen Sie wie im Teil für Ubuntu (Kapitel 3) |
| beim Packen `bsdtar: command not found` | `zip` fehlt |
| `Permission denied` bei einer Datei in `tools/` | starten Sie sie mit `bash` davor: `bash tools/pack-linux.sh` |
| ``linker `x86_64-w64-mingw32-gcc` not found`` | die beiden MinGW-Pakete fehlen (Kapitel 7) |
| `requires rustc 1.…` | Rust ist zu alt: `rustup update` |
| `rustc` wird beendet (`signal: 9`) | zu wenig Arbeitsspeicher: `cargo build --release -j 4` |
| gleich nach dem Herunterladen Fehler im Code von `exoimage-core` oder `exocommon` | eines der beiden hat sich seitdem geändert. Die Stände, die zu diesem Programm gehören, sind `VIEWER` und `COMMON` in [build.yml](../../.github/workflows/build.yml): `git -C ../ExoImageViewer checkout COMMIT` |
| das Programm hat keine Erweiterungen | die erste Zeile von Kapitel 4 |
| `could not connect to display` | es gibt keinen Bildschirm, zum Beispiel über SSH. Zum Testen: `QT_QPA_PLATFORM=offscreen` davor |
