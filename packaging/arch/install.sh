#!/usr/bin/env bash
# Arch Linux (CD-PKG-008) : construit le paquet rusty-cpc depuis ce dépôt et l'installe par pacman.
# Usage : packaging/arch/install.sh [--build-only] [--check]
#   --build-only  construit le paquet sans l'installer
#   --check       lance aussi les tests avant de créer le paquet
# Le paquet est déposé dans target/arch/. Désinstaller : sudo pacman -R rusty-cpc
set -euo pipefail

usage() { sed -n '2,6s/^# \{0,1\}//p' "$0"; }

install=1 check=--nocheck
for a in "$@"; do
    case $a in
        --build-only) install=0 ;;
        --check) check=--check ;;
        -h|--help) usage; exit 0 ;;
        *) echo "option inconnue : $a" >&2; usage >&2; exit 2 ;;
    esac
done

command -v makepkg >/dev/null || { echo "makepkg introuvable : ce script est réservé à Arch Linux" >&2; exit 1; }
[ "$EUID" -ne 0 ] || { echo "à lancer sans sudo : le mot de passe est demandé au moment de l'installation" >&2; exit 1; }

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
export PKGDEST=$root/target/arch BUILDDIR=$root/target/arch/build PKGEXT=.pkg.tar.zst
mkdir -p "$PKGDEST" "$BUILDDIR"

cd "$here"
args=(--force --cleanbuild --clean --syncdeps "$check")
[ "$install" -eq 0 ] || args+=(--install)
makepkg "${args[@]}"
echo "Paquet : $(makepkg --packagelist)"
