#!/usr/bin/env bash
set -euo pipefail

if [[ $# -ne 1 ]]; then
    echo "Usage: $0 OUTPUT_DIRECTORY (requires release builds of the mod and installer)" >&2
    exit 1
fi

root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
mkdir -p -- "$1"
output=$(cd -- "$1" && pwd)
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT

bundle="$stage/visf-pengvin"
mkdir -p -- "$bundle"
cp -- "$root/target/release/libvisf_pengvin.so" "$root/mod.toml" "$bundle/"
cp -- "$root/packaging/README.md" "$bundle/README.md"
cp -r -- "$root/packs" "$bundle/packs"
cp -- "$root/tools/visf-installer/target/release/visf-installer" "$stage/"

cd -- "$stage"
zip -qr visf-pengvin.zip visf-installer visf-pengvin
tar -czf visf-pengvin.tar.gz visf-installer visf-pengvin
mv -- visf-pengvin.zip visf-pengvin.tar.gz "$output/"
