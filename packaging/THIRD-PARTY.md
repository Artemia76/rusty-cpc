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
https://opensource.org/licenses. Aucune ROM du CPC n'est fournie (droits d'Amstrad et de Locomotive Software).
