#!/usr/bin/env bash
# Puts the Windows program together: OUTPUT/exoimagebrowser-VERSION-windows-x86_64.zip with the program and the license.
#
# Usage: pack-windows.sh [OUTPUT_FOLDER]     after `cargo build --release --target x86_64-pc-windows-gnu`, in the project
# folder. Needs zip or bsdtar.

set -euo pipefail

BUILT="${CARGO_TARGET_DIR:-target}/x86_64-pc-windows-gnu/release"
OUTPUT="${1:-dist/windows}"

main() {
    local version folder archive
    version="$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)"
    # Only libraries of Windows itself, none of MinGW.
    if x86_64-w64-mingw32-objdump -p "$BUILT/exoimagebrowser.exe" "$BUILT/example_library.dll" | grep -iE 'DLL Name: (libgcc|libstdc|libwinpthread)'; then
        printf 'pack-windows: the program needs a library of MinGW\n' >&2
        exit 1
    fi
    mkdir -p "$OUTPUT"
    archive="$(realpath "$OUTPUT")/exoimagebrowser-$version-windows-x86_64.zip"
    folder="$(mktemp -d)"
    # shellcheck disable=SC2064 # the value of now
    trap "rm -rf '$folder'" EXIT
    mkdir "$folder/exoimagebrowser"
    cp "$BUILT/exoimagebrowser.exe" LICENSE "$folder/exoimagebrowser/"
    bash ../exocommon/tools/pack-skins.sh "$folder/exoimagebrowser"
    bash tools/pack-plugins.sh "$BUILT" "$folder/exoimagebrowser"
    rm -f "$archive"
    cd "$folder"
    if command -v zip > /dev/null; then
        zip -q -r -X "$archive" exoimagebrowser
    else
        bsdtar -c -f "$archive" --format zip exoimagebrowser
    fi
    ls -l "$archive"
}

main "$@"
