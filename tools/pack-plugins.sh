#!/usr/bin/env bash
# Puts the plugins into the folder of a finished program: tools/pack-plugins.sh FOLDER_WITH_BUILT_PROGRAMS FOLDER
set -euo pipefail

# The file that cargo has built for the plugin $2, whose description is $3, in the folder $1.
built_file() {
    local file
    if grep -q '^type = "library"' "$3"; then
        for file in "$1/lib${2//-/_}".{so,dylib} "$1/${2//-/_}.dll"; do
            [[ -f "$file" ]] && echo "$file" && return
        done
    fi
    file="$1/$2"
    [[ -f "$1/exoimagebrowser.exe" ]] && file="$file.exe"
    echo "$file"
}

main() {
    local built target name ending file from
    built="$(cd "$1" && pwd)"
    target="$(cd "$2" && pwd)/plugins"
    cd "$(dirname "$0")/../plugins"
    for file in */plugin.toml; do
        name="${file%/*}"
        from="$(built_file "$built" "$name" "$file")"
        ending=""
        [[ "$(basename "$from")" == *.* ]] && ending=".${from##*.}"
        mkdir -p "$target/$name"
        # (Under another name first: the plugin may be running.)
        cp "$from" "$target/$name/.new"
        chmod 755 "$target/$name/.new"
        mv -f "$target/$name/.new" "$target/$name/$name$ending"
        cp "$file" "$target/$name/plugin.toml"
        # (The examples are for those who write a plugin: with their source. They are off like those of others.)
        if [[ "$name" == example-* ]]; then
            cp "$name/main.rs" "$target/$name/"
            # (Without ../build.rs, which is not there: it only describes the file for Windows.)
            grep -v '^build = ' "$name/Cargo.toml" > "$target/$name/Cargo.toml"
        fi
    done
}

main "$@"
