#!/usr/bin/env bash
# Puts the plugins into the folder of a finished program: tools/pack-plugins.sh FOLDER_WITH_BUILT_PROGRAMS FOLDER
set -euo pipefail

main() {
    local built target name ending file
    built="$(cd "$1" && pwd)"
    target="$(cd "$2" && pwd)/plugins"
    cd "$(dirname "$0")/../plugins"
    ending=""
    [[ -f "$built/exoimagebrowser.exe" ]] && ending=".exe"
    for file in */plugin.toml; do
        name="${file%/*}"
        # (The examples are for those who write a plugin.)
        [[ "$name" == example-* ]] && continue
        mkdir -p "$target/$name"
        # (Under another name first: the plugin may be running.)
        cp "$built/$name$ending" "$target/$name/.new"
        chmod 755 "$target/$name/.new"
        mv -f "$target/$name/.new" "$target/$name/$name$ending"
        cp "$file" "$target/$name/plugin.toml"
    done
}

main "$@"
