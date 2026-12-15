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

## ROMs système

Les ROMs système sont incluses dans l'exécutable ([assets/roms/](../assets/roms/LISEZMOI.md)) : rien
n'est à déposer. Un fichier déposé ici sous l'un de ces noms remplace celui inclus ; la langue
(réglage `language` de `[machine]`, menu Machine) choisit le nom, avec repli sur l'anglais.

| Modèle | Anglais | Autres langues |
|---|---|---|
| CPC464 | `roms/cpc464.rom` (OS 1.0 + BASIC 1.0, 32 Ko) | `cpc464f.rom`, `cpc464sp.rom` (non inclus) |
| CPC664 | `roms/cpc664.rom` (OS + BASIC 1.1, 32 Ko) | — |
| CPC6128 | `roms/cpc6128.rom` (OS + BASIC 1.1, 32 Ko) | `cpc6128f.rom` (f3), `cpc6128sp.rom` (s3), `cpc6128s.rom` (suédois, non inclus) |
| 664, 6128 | `roms/amsdos.rom` (16 Ko, slot 7) | — |
| 464+/6128+ | `cartridges/AmstradPlus.v4.cpr` | `AmstradPlus.f4.cpr` (français), `AmstradPlus.s4.cpr` (espagnol, non inclus) |

Une autre ROM ou cartouche se choisit dans le menu Machine ou par `--rom` / `--cart`.
