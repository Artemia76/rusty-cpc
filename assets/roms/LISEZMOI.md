# ROMs système incluses

Ces fichiers sont inclus dans l'exécutable de Rusty CPC (module `hypervisor::roms`). Une ROM du même
nom déposée par l'utilisateur dans `roms/` (ou `cartridges/` pour les cartouches) passe avant eux.

## Droits

Amstrad CPC ROMs : Copyright (C) Amstrad plc ; Locomotive BASIC et AMSDOS : Copyright (C) Locomotive
Software Ltd. Ces fichiers ne sont pas sous la licence GPL du projet.

Amstrad a autorisé la diffusion des ROMs du CPC avec les émulateurs, à condition que leurs messages
de copyright restent inchangés et que le programme ou sa documentation indique cette autorisation et
les droits conservés par Amstrad (message de Cliff Lawson, Amstrad plc, 1999). Les fichiers sont
diffusés sans modification, avec l'autorisation d'Amstrad, qui en conserve les droits.

## Fichiers

Noms des ROMs classiques : ceux de MAME (`src/mame/amstrad/amstrad.cpp`), sauf `amsdos.rom`
(`cpcados.rom` chez MAME) et `cpc6128sp.rom` (machine `cpc6128sp`, puce `amstrad_40038.ic103`).
Langue de la ROM : lettre de la bannière du firmware, `v` anglais, `f` français, `s` espagnol.

| Fichier | Contenu | Bannière | Taille | CRC-32 | SHA-1 | Vérification |
|---|---|---|---|---|---|---|
| `cpc464.rom` | CPC 464 anglais : OS 1.0 + BASIC 1.0 | `(v1)` | 32 768 | `40852f25` | `56d39c463da60968d93e58b4ba0e675829412a20` | MAME `cpc464` |
| `cpc664.rom` | CPC 664 anglais : OS + BASIC 1.1 | `(v2)` | 32 768 | `9ab5a036` | `073a7665527b5bd8a148747a3947dbd3328682c8` | MAME `cpc664` |
| `cpc6128.rom` | CPC 6128 anglais : OS + BASIC 1.1 | `(v3)` | 32 768 | `9e827fe1` | `5977adbad3f7c1e0e082cd02fe76a700d9860c30` | MAME `cpc6128` |
| `cpc6128f.rom` | CPC 6128 français (AZERTY) | `(f3)` | 32 768 | `1574923b` | `200d59076dfef36db061d6d7d21d80021cab1237` | MAME `cpc6128f` |
| `cpc6128sp.rom` | CPC 6128 espagnol (ñ) | `(s3)` | 32 768 | `2fa2e7d6` | `1acd01c2c03424a78b32c9440f4d890fb1104815` | MAME `cpc6128sp` |
| `amsdos.rom` | AMSDOS (664, 6128) | — | 16 384 | `1fe22ecd` | `39102c8e9cb55fcc0b9b62098780ed4a3cb6a4bb` | MAME `cpcados.rom` |
| `AmstradPlus.v4.cpr` | Cartouche système 464+ / 6128+ anglaise | `(v4)` | 131 156 | `61a448a4` | `405e341437fab8db477606238af0c20eca2e39ee` | bannière et table QWERTY |
| `AmstradPlus.f4.cpr` | Cartouche système 464+ / 6128+ française | `(f4)` | 131 156 | `9ced247b` | `e5aa80c501cfb435e2cba35ad92e427240394164` | bannière ; seul le bloc 0 (firmware) diffère de la version anglaise |

`cpc6128f.rom` et `cpc6128sp.rom` sont l'assemblage OS (16 Ko) + BASIC (16 Ko) des moitiés
diffusées séparément par d'autres émulateurs ; le résultat est identique octet pour octet à MAME.

Reconnues mais non incluses (absentes des sources) : CPC 6128 suédois-finlandais `cpc6128s.rom`
(MAME `cpc6128s`, CRC `588b5540`). Pas encore de référence pour les 464 français et espagnol ni
pour la cartouche Plus espagnole (`AmstradPlus.s4.cpr`) : ces fichiers peuvent être déposés, sans
être reconnus.
