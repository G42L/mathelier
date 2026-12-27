#!/bin/sh
# Downloads the exact Giac revision this project is tested with.
set -eu
REV=e6a23b066e3469e3b67e7288758dad65c84531f6
DIR="$(cd "$(dirname "$0")/.." && pwd)/third_party/giac"
if [ -e "$DIR" ]; then
    echo "$DIR already exists; delete it to download again."
    exit 0
fi
mkdir -p "$DIR"
git init -q "$DIR"
git -C "$DIR" fetch -q --depth 1 https://github.com/geogebra/giac "$REV"
git -C "$DIR" checkout -q FETCH_HEAD
echo "Giac $REV ready."
