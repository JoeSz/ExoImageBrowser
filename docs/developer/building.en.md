# Building it on a fresh system

Languages: English · [Magyar](building.hu.md) · [Deutsch](building.de.md) · Back: [For developers](en.md)

From an empty system to the running program. Every command in the chapters 1 to 7 was run exactly like this on freshly set up systems (January 2027, version 0.34.1, Rust 1.101). What lies where in the code is in [The source code](code.en.md).

**Contents:** [What it takes](#what-it-takes) · [1. The packages](#1-the-packages) · [2. The sources](#2-the-sources) · [3. Build](#3-build) · [4. Start it](#4-start-it) · [5. Test](#5-test) · [6. Pack it](#6-pack-it) · [7. For Windows](#7-for-windows) · [Other systems](#other-systems) · [If something goes wrong](#if-something-goes-wrong)

## What it takes

| | Time | Disk |
|---|---|---|
| the packages of the system | 1 to 3 minutes | 2 to 3 GB |
| Rust | 15 seconds | 1.5 GB |
| the three projects | 5 seconds | 0.1 GB |
| building for the first time | 5 minutes | 3.3 GB |
| the tests | 4 minutes | 0.7 GB |
| the program for Windows | 5 to 6 minutes | 2.5 GB |

Measured on a laptop with 16 threads and 16 GB of memory; with fewer it takes longer. After a change only ExoImageBrowser itself is built again, not the libraries. The network is only needed the first time.

## 1. The packages

Only the part for your system. The last line of each fetches the current stable Rust.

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

| Package | What for |
|---|---|
| compiler, git, rustup | everything |
| Qt 6 with its (private) headers | draws the window |
| clang, cmake, nasm | libraries in C and C++ that are built along |
| libjpeg-turbo | reads JPEG. Version 3 is needed; Ubuntu has 2.1, that is why it is built in there |
| fontconfig, wayland, libxkbcommon | letters, window and keyboard |
| zip | only for packing |

## 2. The sources

Three projects have to lie **beside each other**: `ExoImageViewer` has the code that reads and writes pictures, `exocommon` what all Exo programs share (settings window, skins).

```bash
mkdir exo && cd exo
git clone https://github.com/JoeSz/ExoImageViewer.git
git clone https://github.com/JoeSz/exocommon.git
git clone https://github.com/JoeSz/ExoImageBrowser.git
cd ExoImageBrowser
```

Everything from here on is typed in the folder `ExoImageBrowser`.

## 3. Build

**Fedora and Arch**

```bash
export QMAKE=/usr/bin/qmake6
cargo build --release
```

**Ubuntu**

```bash
export QMAKE=/usr/bin/qmake6 TURBOJPEG_SOURCE=vendor
cargo build --release --features bundled-jpeg
```

The `export` counts for this terminal only; in a new one type it again.

## 4. Start it

```bash
bash tools/pack-plugins.sh target/release target/release
target/release/exoimagebrowser ~/Pictures
```

The first line puts the plugins beside the program. Without it the program runs, too, but has no plugins.

If you already use ExoImageBrowser, give the one you are working on a folder of its own for settings and index:

```bash
EXOIMAGEBROWSER_DATA=/tmp/trial target/release/exoimagebrowser ~/Pictures
```

## 5. Test

```bash
cargo build --release -p example-program
QT_QPA_PLATFORM=offscreen cargo test --release --workspace
```

On Ubuntu with `--features bundled-jpeg` at the end of the second line. The first line builds the example plugin, which one of the tests starts. The tests need no screen and open no window. What they cover: [Testing](en.md#testing).

## 6. Pack it

```bash
bash tools/pack-linux.sh
```

Makes `dist/linux/exoimagebrowser-VERSION-linux-x86_64.tar.gz` (43 MB): program, plugins and skins in one folder that can lie anywhere. Such a program runs on systems that are as new as the one it was built on, or newer.

## 7. For Windows

The program for Windows is built **on Linux**, here on Ubuntu 26.04. On Windows itself the same works in Ubuntu under [WSL](https://learn.microsoft.com/windows/wsl/install). The chapters 1 and 2 come first, 3 is not needed.

```bash
sudo apt install gcc-mingw-w64-x86-64 g++-mingw-w64-x86-64
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
bash tools/pack-windows.sh
```

Makes `dist/windows/exoimagebrowser-VERSION-windows-x86_64.zip` (43 MB). Unpack it on Windows and start `exoimagebrowser.exe`; nothing has to be installed.

Building directly on Windows, without Linux, was not tried.

## Other systems

GitHub builds Debian 13 (the packages that are given to others, the AppImage, too) and macOS with every change. All steps and packages are in [.github/workflows/build.yml](../../.github/workflows/build.yml).

## If something goes wrong

| You see | It means |
|---|---|
| `failed to read …/ExoImageViewer/crates/…/Cargo.toml` | the three projects do not lie beside each other (chapter 2) |
| `Package 'libturbojpeg' has version '2.1.5', required version is '>= 3.0'` | the libjpeg-turbo of the system is too old: build as in the part for Ubuntu (chapter 3) |
| `bsdtar: command not found` while packing | `zip` is missing |
| `Permission denied` for a file in `tools/` | start it with `bash` in front: `bash tools/pack-linux.sh` |
| ``linker `x86_64-w64-mingw32-gcc` not found`` | the two MinGW packages are missing (chapter 7) |
| `requires rustc 1.…` | the Rust is too old: `rustup update` |
| `rustc` is killed (`signal: 9`) | too little memory: `cargo build --release -j 4` |
| errors in the code of `exoimage-core` or `exocommon` right after cloning | one of the two has changed since. The states that belong to this program are `VIEWER` and `COMMON` in [build.yml](../../.github/workflows/build.yml): `git -C ../ExoImageViewer checkout COMMIT` |
| the program has no plugins | the first line of chapter 4 |
| `could not connect to display` | there is no screen, for example over SSH. For a test: `QT_QPA_PLATFORM=offscreen` in front |
