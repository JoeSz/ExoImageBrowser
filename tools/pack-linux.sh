#!/usr/bin/env bash
# Puts the Linux program together: OUTPUT/exoimagebrowser-VERSION-linux-x86_64.tar.gz with the starter (exoimagebrowser), the program that it
# loads (exoimagebrowser.app, see src/starter.rs), the skins, the plugins and the license.
#
# Usage: pack-linux.sh [OUTPUT_FOLDER]     after `cargo build --release`, in the project folder

set -euo pipefail

BUILT="${CARGO_TARGET_DIR:-target}/release"
OUTPUT="${1:-dist/linux}"

main() {
    local version folder archive
    version="$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)"
    archive="$OUTPUT/exoimagebrowser-$version-linux-x86_64.tar.gz"
    folder="$(mktemp -d)"
    # shellcheck disable=SC2064 # the value of now
    trap "rm -rf '$folder'" EXIT
    mkdir -p "$OUTPUT" "$folder/exoimagebrowser"
    install -m 755 "$BUILT/exoimagebrowser" "$folder/exoimagebrowser/"
    install -m 644 "$BUILT/libexoimagebrowser_app.so" "$folder/exoimagebrowser/exoimagebrowser.app"
    install -m 644 LICENSE "$folder/exoimagebrowser/"
    bash ../exocommon/tools/pack-skins.sh "$folder/exoimagebrowser"
    bash tools/pack-plugins.sh "$BUILT" "$folder/exoimagebrowser"
    tar --create --format=ustar --owner=0 --group=0 --numeric-owner -C "$folder" exoimagebrowser | gzip -9 > "$archive.new"
    mv -f "$archive.new" "$archive"
    ls -l "$archive"
}

main "$@"
