# Composants tiers / Third-party components

Rusty CPC est distribué sous licence GPL-3.0-or-later (fichier `LICENSE`). Il utilise les composants
suivants, chacun sous sa propre licence.

| Composant | Licence | Remarque |
|---|---|---|
| SDL 2 (libsdl.org) | zlib | Lié dans l'exécutable sous Windows et macOS ; bibliothèque du système sous Linux (l'AppImage la contient) |
| sdl2, sdl2-sys | MIT (sdl2-sys : MIT et zlib) | Liaison Rust de SDL 2 |
| dirs, dirs-sys | MIT ou Apache-2.0 | Dossiers de l'utilisateur |
| option-ext | MPL-2.0 | Dépendance de dirs |
| png, fdeflate, flate2, crc32fast, miniz_oxide, adler2, simd-adler32 | MIT ou Apache-2.0 (miniz_oxide : aussi zlib ; simd-adler32 : MIT) | Images PNG, compression |
| gdbstub, num-traits, log, pastey | MIT ou Apache-2.0 | Protocole GDB (`--gdb`) |
| managed | 0BSD | Dépendance de gdbstub |
| bitflags, cfg-if, lazy_static, libc | MIT ou Apache-2.0 | Utilitaires |

## zlib (SDL 2)

    Copyright (C) 1997-2025 Sam Lantinga <slouken@libsdl.org>

    This software is provided 'as-is', without any express or implied warranty. In no event will the
    authors be held liable for any damages arising from the use of this software.

    Permission is granted to anyone to use this software for any purpose, including commercial
    applications, and to alter it and redistribute it freely, subject to the following restrictions:

    1. The origin of this software must not be misrepresented; you must not claim that you wrote the
       original software. If you use this software in a product, an acknowledgment in the product
       documentation would be appreciated but is not required.
    2. Altered source versions must be plainly marked as such, and must not be misrepresented as
       being the original software.
    3. This notice may not be removed or altered from any source distribution.

Les textes complets des licences MIT, Apache-2.0 et MPL-2.0 sont disponibles sur
https://opensource.org/licenses.

## ROMs système du CPC

Les ROMs système des CPC 464, 664 et 6128 (anglais, 6128 français et espagnol), l'AMSDOS et la
cartouche système des 464+ et 6128+ (anglaise et française) sont incluses dans l'exécutable. Elles
ne sont pas sous licence GPL :

    Amstrad CPC ROMs : Copyright (C) Amstrad plc ; Locomotive BASIC et AMSDOS :
    Copyright (C) Locomotive Software Ltd.

Amstrad a autorisé la diffusion de ces ROMs avec les émulateurs, à condition que leurs messages de
copyright restent inchangés et que le programme ou sa documentation indique cette autorisation et
les droits conservés par Amstrad (message de Cliff Lawson, Amstrad plc, 1999). Rusty CPC les
diffuse sans modification, avec l'autorisation d'Amstrad, qui en conserve les droits. Les fichiers
et leurs empreintes sont décrits dans `assets/roms/LISEZMOI.md` des sources.

Amstrad CPC ROMs are included with the permission of Amstrad plc, which retains its copyright.

## Cassette de démonstration « Welcome to Amsoft »

La cassette de démonstration livrée avec les CPC 464 (faces A et B) est incluse dans l'exécutable et
copiée dans le dossier `tapes/`. Elle n'est pas sous licence GPL :

    Welcome to Amsoft : Copyright (C) 1984 Amsoft (Amstrad Consumer Electronics plc).

Elle est diffusée sans modification, avec la même autorisation d'Amstrad que les ROMs (message de
Cliff Lawson, Amstrad plc, 1999), Amstrad en conservant les droits. Fichiers et empreintes :
`assets/demos/LISEZMOI.md` des sources.

The "Welcome to Amsoft" demonstration tape is included with the permission of Amstrad plc, which
retains its copyright.
