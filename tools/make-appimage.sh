#!/usr/bin/env bash
# Packs the built Linux program with the libraries it needs into one file that runs without installing anything:
#   exoimagebrowser-VERSION-linux-x86_64.AppImage  and  SHA256SUMS.txt
#
# Usage: APPIMAGETOOL=/path/to/appimagetool-x86_64.AppImage make-appimage.sh [OUTPUT_FOLDER]
# Run it in the project folder after `cargo build --release` (Qt 6 with its Svg and Wayland parts). The same way as in
# ExoImageViewer. The releases are built on Debian 13 (.github/workflows/build.yml): what is built on an older system also
# runs on newer ones, not the other way round. Debian: QT_PLUGINS=/usr/lib/x86_64-linux-gnu/qt6/plugins
# appimagetool: https://github.com/AppImage/appimagetool/releases (it fetches the start part of AppImages itself).
#
# The Qt plugins look for libraries three folders above their own (qt6/plugins/KIND), so they lie as in the system.
# The program lies beside its libraries, and build.rs has written that into it; qt.conf names the
# Qt plugins. So no LD_LIBRARY_PATH is needed: the programs of the system that are started from here (the viewer, ffmpeg,
# the file manager) keep the libraries of the system.

set -euo pipefail

BUILT="${CARGO_TARGET_DIR:-target}/release"
STARTER="$BUILT/exoimagebrowser"
# The program itself, which the starter loads (src/starter.rs): it lies beside the libraries that it needs.
PROGRAM="$BUILT/libexoimagebrowser_app.so"
OUTPUT="${1:-dist/linux}"
APPIMAGETOOL="${APPIMAGETOOL:-appimagetool}"
QT_PLUGINS="${QT_PLUGINS:-/usr/lib/qt6/plugins}"

# Left to the system: every desktop has them, and they have to fit its kernel, graphics driver or font settings
# (after the list of the AppImage project, github.com/AppImage/pkg2appimage/blob/master/excludelist).
SYSTEM_LIBRARIES='^(ld-linux.*|libc|libm|libdl|librt|libpthread|libresolv|libutil|libGL|libEGL|libGLX|libGLdispatch|libOpenGL|libdrm|libgbm|libvulkan|libX11|libX11-xcb|libxcb|libwayland-client|libfontconfig|libfreetype|libharfbuzz|libexpat|libz)\.so'

# Without the ones for OpenGL and embedded screens, and without styles: the program draws by itself.
PLUGINS=(
    platforms/libqxcb.so
    platforms/libqwayland.so
    # (its name before Qt 6.10)
    platforms/libqwayland-generic.so
    platforms/libqoffscreen.so
    platformthemes/libqxdgdesktopportal.so
    platforminputcontexts/libcomposeplatforminputcontextplugin.so
    platforminputcontexts/libibusplatforminputcontextplugin.so
    wayland-shell-integration/libxdg-shell.so
    wayland-decoration-client/libbradient.so
    wayland-decoration-client/libadwaita.so
    iconengines/libqsvgicon.so
    imageformats/libqsvg.so
    imageformats/libqico.so
)

die() {
    printf 'make-appimage: %s\n' "$1" >&2
    exit 1
}

# The libraries a file needs, by their place. (Those that are missing here would be missing in the AppImage too.)
needed_by() {
    local list
    list="$(LC_ALL=C ldd "$1")"
    if grep -q 'not found' <<< "$list"; then
        die "$1: $(grep 'not found' <<< "$list" | tr -s ' \t\n' ' ')"
    fi
    awk '$2 == "=>" && $3 ~ /^\// { print $3 }' <<< "$list"
}

main() {
    local version folder app libraries file name image
    local -a sources

    [[ -x "$STARTER" && -f "$PROGRAM" ]] || die "$PROGRAM is missing: cargo build --release"
    command -v "$APPIMAGETOOL" > /dev/null || die "appimagetool is missing (set APPIMAGETOOL)"
    version="$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)"
    mkdir -p "$OUTPUT"

    folder="$(mktemp -d)"
    # shellcheck disable=SC2064 # the value of now
    trap "rm -rf '$folder'" EXIT
    app="$folder/ExoImageBrowser.AppDir"
    libraries="$app/usr/lib/exoimagebrowser"
    mkdir -p "$app/usr/bin" "$libraries/qt6/plugins" "$app/usr/share/licenses/exoimagebrowser"

    cp "$STARTER" "$app/usr/bin/"
    cp "$PROGRAM" "$libraries/"
    bash ../exocommon/tools/pack-skins.sh "$app/usr/bin"
    bash tools/pack-plugins.sh "$BUILT" "$app/usr/bin"
    cp LICENSE "$app/usr/share/licenses/exoimagebrowser/"
    printf '[Paths]\nPrefix = ../lib/exoimagebrowser\nPlugins = qt6/plugins\n' > "$app/usr/bin/qt.conf"
    sources=("$PROGRAM")
    for name in "${PLUGINS[@]}"; do
        file="$QT_PLUGINS/$name"
        if [[ ! -f "$file" ]]; then
            printf 'make-appimage: left out, not installed here: %s\n' "$name" >&2
            continue
        fi
        install -D "$file" "$libraries/qt6/plugins/$name"
        sources+=("$file")
    done
    for file in "${sources[@]}"; do
        needed_by "$file"
    done | sort -u | while read -r file; do
        name="$(basename "$file")"
        [[ "$name" =~ $SYSTEM_LIBRARIES ]] || cp -L "$file" "$libraries/$name"
    done

    # (The same as in src/integrate.rs, which makes the entry in the menu.)
    # The start part of the AppImage runs AppRun; menus read the desktop file and the icon beside it.
    ln -s usr/bin/exoimagebrowser "$app/AppRun"
    cp ui/icons/exoimagebrowser.svg "$app/exoimagebrowser.svg"
    # (This one has to be a PNG.)
    cp ui/icons/exoimagebrowser.png "$app/.DirIcon"
    cat > "$app/exoimagebrowser.desktop" <<- DESKTOP
		[Desktop Entry]
		Type=Application
		Name=ExoImageBrowser
		GenericName=Image Browser
		GenericName[de]=Bildverwaltung
		GenericName[hu]=Képböngésző
		Comment=Look through, sort and tidy up pictures
		Comment[de]=Bilder ansehen, sortieren und aufräumen
		Comment[hu]=Képek átnézése, válogatása és rendezése
		Exec=exoimagebrowser %f
		Icon=exoimagebrowser
		Terminal=false
		StartupWMClass=exoimagebrowser
		Categories=Graphics;Viewer;Photography;
		MimeType=inode/directory;
		X-AppImage-Version=$version
	DESKTOP

    # The name tells the version: update scripts compare it with the newest release.
    image="exoimagebrowser-$version-linux-x86_64.AppImage"
    # (Unpacks itself: works without FUSE, too.)
    ARCH=x86_64 VERSION="$version" "$APPIMAGETOOL" --appimage-extract-and-run --no-appstream "$app" "$folder/$image"
    chmod +x "$folder/$image"
    mv -f "$folder/$image" "$OUTPUT/$image"
    (cd "$OUTPUT" && sha256sum "$image" > SHA256SUMS.txt)

    printf '%s/%s\n' "$OUTPUT" "$image"
    printf 'needs glibc %s or newer\n' "$(find "$app" -type f \( -name '*.so*' -o -name exoimagebrowser \) -print0 |
        xargs -0 objdump -T 2> /dev/null | grep -o 'GLIBC_[0-9.]*' | sort -Vu | tail -n 1 | cut -d_ -f2)"
}

main "$@"
