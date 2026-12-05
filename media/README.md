# Médias de l'émulateur

Cette arborescence est l'image exacte du dossier `rusty-cpc/` de la carte SD du Raspberry Pi.
Sur PC, le frontal de dev monte `media/` comme `sd:/rusty-cpc/`.
Aucun fichier média n'est versionné (droits d'auteur) : seule la structure l'est.

| Dossier | Contenu | Formats |
|---|---|---|
| `roms/` | ROMs système et d'extension | `.rom` (16 Ko par ROM, ou 32 Ko OS+BASIC) |
| `cartridges/` | Cartouches 464+/6128+/GX4000, dont la cartouche système | `.cpr` |
| `tapes/` | Cassettes | `.cdt`, `.tzx`, `.voc`, `.wav` |
| `disks/` | Disquettes 3" | `.dsk` (standard ou étendu) |
| `snapshots/` | Sauvegardes d'état (`rapide.sna` : snapshot rapide F6/F7) | `.sna` |
| `screenshots/` | Captures d'écran (F3) | `.png` |

Chaque média peut aussi rester dans son archive `.zip` : le navigateur ouvre l'archive comme un dossier
(une disquette modifiée y est réécrite), et `rusty-cpc --disk jeu.zip` prend le premier média du bon type.

## ROMs attendues par modèle

| Modèle | Fichier(s) |
|---|---|
| CPC464 | `roms/cpc464.rom` (OS 1.0 + BASIC 1.0, 32 Ko) |
| CPC664 | `roms/cpc664.rom` (OS + BASIC 1.1, 32 Ko) + `roms/amsdos.rom` (16 Ko, slot 7) |
| CPC6128 | `roms/cpc6128.rom` (OS + BASIC 1.1, 32 Ko) + `roms/amsdos.rom` (16 Ko, slot 7) |
| 464+/6128+ | `cartridges/AmstradPlus.f4.cpr` (cartouche système française, par défaut) ou `cartridges/plus_en.cpr` (anglaise, `--cart`) |
| Variantes du 6128 | `roms/cpc6128f.rom` (française, f3), `roms/cpc6128s.rom` (suédoise, v3 Sv), choisies par `--rom` |

Les noms seront configurables dans l'hyperviseur (menu Machine → ROMs).
