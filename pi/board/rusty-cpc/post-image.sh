#!/bin/bash
# Image SD (CD-PIS-005) : boot (FAT32), système (squashfs), RUSTYCPC (FAT32).
set -e
BOARD_DIR="$(dirname "$0")"
GENIMAGE_CFG="$BINARIES_DIR/genimage.cfg"
GENIMAGE_TMP="$BUILD_DIR/genimage.tmp"

# partition boot : micrologiciel, config.txt, cmdline.txt, overlays, arbres de périphériques, noyau
FILES=()
for i in "$BINARIES_DIR"/*.dtb "$BINARIES_DIR"/rpi-firmware/*; do
	[ -e "$i" ] || continue
	FILES+=("${i#"$BINARIES_DIR"/}")
done
FILES+=("Image")
BOOT_FILES=$(printf '\t\t\t"%s",\n' "${FILES[@]}")

# contenu initial de RUSTYCPC : dossiers vides, notes, témoin d'agrandissement (CD-PIS-007)
rm -rf "$BINARIES_DIR/rustycpc"
mkdir -p "$BINARIES_DIR/rustycpc"
cp -r "$BOARD_DIR/rustycpc/." "$BINARIES_DIR/rustycpc/"
for d in roms disks tapes cartridges snapshots screenshots; do
	mkdir -p "$BINARIES_DIR/rustycpc/$d"
done
# CD-DSK-021 : cassette de démonstration incluse (assets/demos/), comme au premier lancement sur PC
cp "$BR2_EXTERNAL_RUSTY_CPC_PATH"/../assets/demos/*.cdt "$BINARIES_DIR/rustycpc/tapes/"
touch "$BINARIES_DIR/rustycpc/.agrandir"
MEDIA_FILES=$(cd "$BINARIES_DIR" && printf '\t\t\t"%s",\n' rustycpc/* rustycpc/.agrandir)

sed -e "s|#BOOT_FILES#|${BOOT_FILES//$'\n'/\\n}|" -e "s|#MEDIA_FILES#|${MEDIA_FILES//$'\n'/\\n}|" \
	"$BOARD_DIR/genimage.cfg.in" > "$GENIMAGE_CFG"

trap 'rm -rf "$ROOTPATH_TMP"' EXIT
ROOTPATH_TMP="$(mktemp -d)"
rm -rf "$GENIMAGE_TMP"
genimage --rootpath "$ROOTPATH_TMP" --tmppath "$GENIMAGE_TMP" \
	--inputpath "$BINARIES_DIR" --outputpath "$BINARIES_DIR" --config "$GENIMAGE_CFG"

# image compressée, nommée d'après la version du workspace
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' "$BR2_EXTERNAL_RUSTY_CPC_PATH/../Cargo.toml" | head -n1)
xz -T0 -6 -c "$BINARIES_DIR/sdcard.img" > "$BINARIES_DIR/rusty-cpc-$VERSION-pi.img.xz"
echo "image : $BINARIES_DIR/rusty-cpc-$VERSION-pi.img.xz"
