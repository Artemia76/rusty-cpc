# 05 — Recette (validation des exigences)

Chaque procédure valide une ou plusieurs exigences de [01-exigences.md](01-exigences.md).
Statut : ⬜ non jouée, ✅ passée, ❌ échouée.

| ID | Exigence | Procédure | Critère d'acceptation | Statut |
|---|---|---|---|---|
| REC-EMU-003 | EX-EMU-003 | `cargo test --release -p cpc-core --test z80_suites -- --ignored` | zexdoc, zexall et z80test (full, doc, ccf, memptr) : 0 échec | ✅ phase 1 |
| REC-EMU-001 | EX-EMU-001 | Lancer le frontal desktop sur chaque modèle (464, 664, 6128) | Message de démarrage du modèle, puis `Ready` ; `PRINT 2+2` affiche `4` | 🟡 automatisé (SYS-MAC-003 + test de fumée sans affichage) ; essai à l'écran et au clavier à faire par l'utilisateur |
| REC-EMU-008a | EX-EMU-008 | `SOUND 1,200,100,15` puis `SOUND 1,100,50,15,1` (enveloppe) | Son audible, hauteur et durée correctes | ⬜ essai d'écoute par l'utilisateur |
| REC-EMU-004 | EX-EMU-004 | Démos de référence à effets de raster (liste à constituer) | Rendu identique à la capture de référence | ⬜ phase 3 |
| REC-EMU-006 | EX-EMU-006 | Charger `media/tapes/Sapiens…cdt` et `Krakout…cdt` | Le jeu démarre et est jouable | ⬜ phase 3 |
| REC-EMU-002 | EX-EMU-002 | 6128+ avec `AmstradPlus.f4.cpr` | Menu de la cartouche système, puis BASIC | ⬜ phase 4 |
| REC-HYP-001 | EX-HYP-001 | Appuyer sur F12 en cours de jeu | Pause immédiate, menu affiché, puis reprise à l'identique | ⬜ phase 5 |
| REC-PLT-001 | EX-PLT-001 | Démarrer le Pi 4 avec l'image SD | Écran BASIC affiché en HDMI | ⬜ phase 6-7 |

_Les autres procédures sont ajoutées au démarrage de la phase qui les concerne._

## Points ouverts

- Phase 2 : après `border 6:paper 2:ink 1,24:mode 0`, une partie du texte saisi s'affiche sur fond pen 2. C'est probablement le comportement normal du firmware (MODE ne remet pas PAPER à zéro), mais il faut le comparer à un émulateur de référence en phase 3.
