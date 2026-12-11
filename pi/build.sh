#!/bin/sh
# Construit l'image SD du Pi (CD-PIS-001) : télécharge la version de Buildroot fixée, puis
# make rusty_cpc_pi_defconfig && make, hors du dépôt.
#   pi/build.sh              construction complète (première fois : environ une heure)
#   pi/build.sh menuconfig   toute cible de Buildroot
# Dossier de travail : $RUSTY_PI_WORK (par défaut target/pi du dépôt).
# Téléchargements : $BR2_DL_DIR (par défaut $RUSTY_PI_WORK/dl), à garder en cache.
set -e
BUILDROOT_VERSION=2026.11
PI_DIR=$(cd "$(dirname "$0")" && pwd)
WORK=${RUSTY_PI_WORK:-$PI_DIR/../target/pi}
BR=$WORK/buildroot-$BUILDROOT_VERSION
OUT=$WORK/output
export BR2_DL_DIR=${BR2_DL_DIR:-$WORK/dl}

mkdir -p "$WORK"
if [ ! -f "$BR/Makefile" ]; then
	git clone --quiet --depth 1 --branch "$BUILDROOT_VERSION" https://gitlab.com/buildroot.org/buildroot.git "$BR"
fi
if [ ! -f "$OUT/.config" ] || [ "$PI_DIR/configs/rusty_cpc_pi_defconfig" -nt "$OUT/.config" ]; then
	make -C "$BR" O="$OUT" BR2_EXTERNAL="$PI_DIR" rusty_cpc_pi_defconfig
fi
# Le paquet rusty-cpc (SITE_METHOD local) n'est recopié qu'une fois par Buildroot : pour une
# construction complète, ses étapes sont relancées (cargo ne recompile que ce qui a changé).
if [ $# -eq 0 ]; then
	rm -f "$OUT"/build/rusty-cpc-local/.stamp_*
fi
make -C "$BR" O="$OUT" "$@"
ls -l "$OUT"/images/*.img.xz 2>/dev/null || true
