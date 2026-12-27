#!/usr/bin/env bash
# Finishes the files of a release and prints its text:
#   .github/scripts/release_files.sh <folder> <tag> <Flint commit it was tested on> > notes.md
# The folder holds the plugins as <plugin>-<version>.wasm and the companion mod. It gets the zip
# with every plugin, THIRD_PARTY_NOTICES.md and SHA256SUMS.txt.
set -euo pipefail
dist=$(realpath "$1"); tag=$2; flint=$3
cd "$(dirname "$0")/../.."
repo=${GITHUB_REPOSITORY:-SiderealEmu/FLINT-MC-PLUGINS}

{ cat THIRD_PARTY_NOTICES.md; echo; tools/library_licenses.py; } > "$dist/THIRD_PARTY_NOTICES.md"

# The zip goes into a server's plugins folder as it is. sources.txt tells Flint where the newer
# versions are, for `/plugins updates`.
cd "$dist"
all=$(mktemp -d)
cp ./*.wasm "$all/"
plugins="| Plugin | Version | What it is |"$'\n'"|---|---|---|"
for file in *.wasm; do
    name=${file%.wasm}
    echo "${name%%-*} https://github.com/$repo/releases/download/current/plugins.json"
    # What it is comes from the table in README.md.
    about=$(sed -n "s/^| \[\`${name%%-*}\`\]([^)]*) | //p" "$OLDPWD/README.md")
    [ -n "$about" ] || { echo "README.md has no line for ${name%%-*}" >&2; exit 1; }
    plugins+=$'\n'"| [\`${name%%-*}\`](https://github.com/$repo/tree/$tag/plugins/${name%%-*}) | ${name#*-} | $about"
done > "$all/sources.txt"
rm -f flint-plugins-*.zip
(cd "$all" && zip -q -9 "$dist/flint-plugins-$tag.zip" ./*)
rm -r "$all"
sha256sum -- *.wasm *.zip *.jar > SHA256SUMS.txt

companion=$(ls flint-companion-*.jar); companion=${companion#flint-companion-}
text=$(cat "$OLDPWD/.github/release-notes.md")
text=${text//@TAG@/$tag}; text=${text//@REPO@/$repo}; text=${text//@FLINT@/$flint}
text=${text//@COMPANION@/${companion%.jar}}
printf '%s\n' "${text//@PLUGINS@/$plugins}"
