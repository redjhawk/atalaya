#!/bin/sh
# Builds the Magisk module ZIP: agent/dist/atalaya-agent-<version>.zip. Unsigned: signing is ADR 0002's pipeline.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
version=$(sed -n 's/^version=//p' "$here/module/module.prop")
mkdir -p "$here/dist"
out="$here/dist/atalaya-agent-$version.zip"
rm -f "$out"
# Fixed timestamps and order, so the same sources give the same ZIP.
(cd "$here/module" && find . -type f | LC_ALL=C sort | sed 's|^\./||' |
    TZ=UTC xargs touch -t 202601010000 && find . -type f | LC_ALL=C sort | sed 's|^\./||' | zip -q -X -@ "$out")
echo "$out"
