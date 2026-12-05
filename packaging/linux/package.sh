#!/usr/bin/env bash
# Paquets Linux hors .deb (CD-PKG-003) : archive .tar.gz (pour rusty-cpc-bin) et AppImage.
# Usage : packaging/linux/package.sh <binaire> <version> <arch: x86_64|aarch64> <dossier de sortie>
# AppImage : linuxdeploy est téléchargé s'il n'est pas dans le PATH (LINUXDEPLOY=chemin pour l'imposer).
set -euo pipefail

bin=$1 version=$2 arch=$3 out=$4
root=$(cd "$(dirname "$0")/../.." && pwd)
id=io.github.artemia76.RustyCPC
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$out"
out=$(cd "$out" && pwd)

# arborescence usr/ commune
stage() {
    local d=$1
    install -Dm755 "$bin" "$d/usr/bin/rusty-cpc"
    install -Dm644 "$root/packaging/linux/$id.desktop" "$d/usr/share/applications/$id.desktop"
    install -Dm644 "$root/packaging/linux/$id.metainfo.xml" "$d/usr/share/metainfo/$id.metainfo.xml"
    install -Dm644 "$root/packaging/linux/rusty-cpc.xml" "$d/usr/share/mime/packages/rusty-cpc.xml"
    for s in 16 24 32 48 64 128 256 512; do
        install -Dm644 "$root/assets/icons/rusty-cpc-$s.png" "$d/usr/share/icons/hicolor/${s}x$s/apps/$id.png"
    done
    install -Dm644 "$root/LICENSE" "$d/usr/share/licenses/rusty-cpc/LICENSE"
    install -Dm644 "$root/packaging/THIRD-PARTY.md" "$d/usr/share/doc/rusty-cpc/THIRD-PARTY.md"
}

# archive : usr/ à la racine
stage "$work/tar"
tar -C "$work/tar" --owner=0 --group=0 -czf "$out/rusty-cpc-$version-linux-$arch.tar.gz" usr
echo "$out/rusty-cpc-$version-linux-$arch.tar.gz"

# AppImage : linuxdeploy copie libSDL2 et ses dépendances dans l'image
stage "$work/AppDir"
ld=${LINUXDEPLOY:-$(command -v "linuxdeploy-$arch.AppImage" || true)}
if [ -z "$ld" ]; then
    ld=$work/linuxdeploy-$arch.AppImage
    curl -fsSL -o "$ld" "https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-$arch.AppImage"
    chmod +x "$ld"
fi
(
    cd "$work"
    APPIMAGE_EXTRACT_AND_RUN=1 ARCH=$arch LDAI_OUTPUT="rusty-cpc-$version-$arch.AppImage" \
        "$ld" --appdir AppDir --desktop-file "AppDir/usr/share/applications/$id.desktop" \
        --icon-file "AppDir/usr/share/icons/hicolor/256x256/apps/$id.png" --output appimage
)
mv "$work/rusty-cpc-$version-$arch.AppImage" "$out/"
echo "$out/rusty-cpc-$version-$arch.AppImage"
