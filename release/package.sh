#!/usr/bin/env bash
set -euo pipefail

if [[ $# -ne 1 ]]; then
    echo "Usage: $0 RELEASE_DIR (containing visf-installer and visf-pengvin/{libvisf_pengvin.so,mod.toml,packs/})" >&2
    exit 2
fi

script_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
release_dir=$(cd -- "$1" && pwd)
mod_dir="$release_dir/visf-pengvin"

staging_dir=$(mktemp -d "$release_dir/.visf-package.XXXXXXXX")
trap 'rm -rf -- "$staging_dir"' EXIT

package_dir="$staging_dir/visf-pengvin"
mkdir -- "$package_dir"
cp -p -- "$release_dir/visf-installer" "$staging_dir/"
cp -p -- "$mod_dir/libvisf_pengvin.so" "$mod_dir/mod.toml" "$package_dir/"
cp -Rp -- "$mod_dir/packs" "$package_dir/"
install -m 0644 -- "$script_dir/README.md" "$package_dir/README.md"

bsdtar --format zip -cf "$staging_dir/visf-pengvin.zip" -C "$staging_dir" visf-installer visf-pengvin
bsdtar -czf "$staging_dir/visf-pengvin.tar.gz" -C "$staging_dir" visf-installer visf-pengvin
mv -f -- "$staging_dir/visf-pengvin.zip" "$staging_dir/visf-pengvin.tar.gz" "$release_dir/"
