#!/usr/bin/env bash
# Paquet macOS (CD-PKG-006) : Rusty CPC.app dans une image disque .dmg. À lancer sur macOS.
# Usage : packaging/macos/package.sh <binaire (universel)> <version> <dossier de sortie>
set -euo pipefail

bin=$1 version=$2 out=$3
root=$(cd "$(dirname "$0")/../.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$out"

app="$work/dmg/Rusty CPC.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
install -m755 "$bin" "$app/Contents/MacOS/rusty-cpc"
sed "s/@VERSION@/$version/g" "$root/packaging/macos/Info.plist" > "$app/Contents/Info.plist"
cp "$root/LICENSE" "$root/packaging/THIRD-PARTY.md" "$app/Contents/Resources/"

# icône .icns depuis les PNG
set_dir="$work/rusty-cpc.iconset"
mkdir -p "$set_dir"
for s in 16 32 128 256 512; do
    cp "$root/assets/icons/rusty-cpc-$s.png" "$set_dir/icon_${s}x$s.png"
done
cp "$root/assets/icons/rusty-cpc-32.png" "$set_dir/icon_16x16@2x.png"
cp "$root/assets/icons/rusty-cpc-64.png" "$set_dir/icon_32x32@2x.png"
cp "$root/assets/icons/rusty-cpc-256.png" "$set_dir/icon_128x128@2x.png"
cp "$root/assets/icons/rusty-cpc-512.png" "$set_dir/icon_256x256@2x.png"
iconutil -c icns "$set_dir" -o "$app/Contents/Resources/rusty-cpc.icns"

# CD-PKG-007 : signature ad hoc (obligatoire sur Apple Silicon) ; Developer ID si MACOS_SIGN_IDENTITY
codesign --force --deep --options runtime --sign "${MACOS_SIGN_IDENTITY:--}" "$app"

ln -s /Applications "$work/dmg/Applications"
dmg="$out/Rusty-CPC-$version-macos.dmg"
hdiutil create -volname "Rusty CPC" -srcfolder "$work/dmg" -fs HFS+ -format UDZO -ov "$dmg"
echo "$dmg"
