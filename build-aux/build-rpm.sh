#!/bin/sh
# Build the Nanago RPM locally (Fedora / Nobara).
#
#   build-aux/build-rpm.sh
#
# Prepares the three sources (git archive of HEAD, the 7-Zip ZS tarball and a
# `cargo vendor` tarball so the build is offline) and runs rpmbuild.
# Result: rpmbuild/RPMS/<arch>/nanago-<version>-1.<dist>.<arch>.rpm
#
# Build dependencies (once):
#   sudo dnf install rpm-build meson cargo rust gcc gcc-c++ make \
#       blueprint-compiler gettext desktop-file-utils appstream \
#       glib2-devel gtk4-devel libadwaita-devel hicolor-icon-theme
set -eu

cd "$(dirname "$0")/.."
root="$PWD"

version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n1)"
zs_tag="v26.05-v1.5.7-R1"
zs_sha256="610b2948db0bdb398e318dfea1c27c438ac0fc05ca8171248f38506abb14a520"
zs_url="https://github.com/mcmilk/7-Zip-zstd/archive/refs/tags/${zs_tag}.tar.gz"

[ -f LICENSE ] || { echo "Missing LICENSE file in the repo root (GPL-3.0 text)." >&2; exit 1; }
if [ -n "$(git status --porcelain)" ]; then
    echo "Warning: uncommitted changes. The RPM is built from the last commit (HEAD)." >&2
fi

top="${RPM_TOPDIR:-$root/rpmbuild}"
mkdir -p "$top/SOURCES" "$top/BUILD" "$top/RPMS" "$top/SRPMS" "$top/SPECS"

echo "==> Source: nanago-$version.tar.gz (git HEAD)"
git archive --format=tar.gz --prefix="nanago-$version/" \
    -o "$top/SOURCES/nanago-$version.tar.gz" HEAD

zs_file="$top/SOURCES/7-Zip-zstd-$zs_tag.tar.gz"
if [ ! -f "$zs_file" ]; then
    echo "==> Downloading 7-Zip ZS $zs_tag"
    curl -fL -o "$zs_file" "$zs_url"
fi
echo "$zs_sha256  $zs_file" | sha256sum -c -

echo "==> Vendoring crates (cargo vendor)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
git archive HEAD | tar -x -C "$tmp"
( cd "$tmp" && cargo vendor --locked vendor >/dev/null )
tar -C "$tmp" -cJf "$top/SOURCES/nanago-$version-vendor.tar.xz" vendor

echo "==> rpmbuild"
rpmbuild -ba \
    --define "_topdir $top" \
    --define "nanago_version $version" \
    packaging/rpm/nanago.spec

echo
echo "Done:"
find "$top/RPMS" "$top/SRPMS" -name '*.rpm'
