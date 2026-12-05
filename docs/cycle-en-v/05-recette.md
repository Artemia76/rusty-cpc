# 05 — Recette (validation des exigences)

Chaque procédure valide une ou plusieurs exigences de [01-exigences.md](01-exigences.md).
Statut : ⬜ non jouée, ✅ passée, ❌ échouée.

| ID | Exigence | Procédure | Critère d'acceptation | Statut |
|---|---|---|---|---|
| REC-EMU-003 | EX-EMU-003 | `cargo test --release -p cpc-core --test z80_suites -- --ignored` | zexdoc, zexall et z80test (full, doc, ccf, memptr) : 0 échec | ✅ phase 1 |
| REC-EMU-001 | EX-EMU-001 | Lancer le frontal desktop sur chaque modèle (464, 664, 6128) | Message de démarrage du modèle, puis `Ready` ; `PRINT 2+2` affiche `4` | 🟡 automatisé (SYS-MAC-003 + test de fumée sans affichage) ; essai à l'écran et au clavier à faire par l'utilisateur |
| REC-EMU-008a | EX-EMU-008 | `SOUND 1,200,100,15` puis `SOUND 1,100,50,15,1` (enveloppe) | Son audible, hauteur et durée correctes | ⬜ essai d'écoute par l'utilisateur |
| REC-EMU-004 | EX-EMU-004 | Démos de référence à effets de raster (liste à constituer) | Rendu identique à la capture de référence | ⬜ Shaker 2.7 (`media/disks/shaker27.dsk`) fonctionne : menu affiché, « CRTC 1 » détecté sur 6128. Ses tests se comparent visuellement aux photos de machines réelles (compendium shaker.logonsystem.eu) : base de travail d'une phase d'exactitude du CRTC |
| REC-EMU-005 | EX-EMU-005 | 6128 avec un disque : `SAVE`, `CAT`, `LOAD` ; puis un jeu du commerce en DSK/EDSK protégé | Fichier relu à l'identique ; le jeu démarre | 🟡 SAVE/CAT/LOAD automatisé (SYS-MED-001) ; Sorcery (données hors catalogue) et Chip's Challenge (disque 1 sur 2) se chargent (SYS-MED-004) ; pas encore de jeu à protection qui mesure les délais du disque |
| REC-EMU-006 | EX-EMU-006 | Charger `media/tapes/Sapiens…cdt` et `Krakout…cdt` (`cpcrpi-desktop 464 --tape F`, puis `RUN"`) | Le jeu démarre et est jouable | 🟡 chargement complet des deux jeux vérifié (SYS-MED-002, captures de l'écran titre) ; jouabilité à vérifier par l'utilisateur ; option turbo reportée |
| REC-EMU-007 | EX-EMU-007 | `--save-sna` puis `--sna` sur un programme BASIC | Le programme est restauré | ✅ phase 3 (SYS-MED-003 + test de fumée) |
| REC-EMU-002 | EX-EMU-002 | `cpcrpi-desktop 6128+` (cartouche `AmstradPlus.f4.cpr`) : menu, F1 pour le BASIC, F2 pour Burnin' Rubber | Menu de la cartouche système, puis BASIC ; le jeu s'affiche comme sur la référence | 🟡 menu et BASIC automatisés (SYS-PLS-001/002) ; Burnin' Rubber : écran titre et image en course identiques à MAME `cpc6128p` (sprites, partage d'écran, palette 12 bits) ; son DMA et jouabilité à vérifier par l'utilisateur |
| REC-HYP-001 | EX-HYP-001 | Appuyer sur F12 en cours de jeu | Pause immédiate, menu affiché, puis reprise à l'identique | 🟡 automatisé (INT-009, SYS-HYP-001) ; essai interactif par l'utilisateur à faire |
| REC-HYP-002 | EX-HYP-002 | Menu Machine : passer en 464, « Mise sous tension » ; puis Reset | Le 464 démarre ; le reset revient à l'écran de démarrage | ⬜ essai interactif |
| REC-HYP-003 | EX-HYP-003 | Menu Médias : insérer `Sorcery.dsk` en A:, `CAT` ; insérer une cassette, `RUN"` ; sauver puis charger un snapshot | Catalogue affiché ; la cassette se charge ; le snapshot restaure l'état | 🟡 insertion, éjection, réécriture et snapshot automatisés (INT-009) ; essai interactif à faire |
| REC-HYP-004 | EX-HYP-004 | Menu Clavier : agencement de son clavier, mode symbolique ; taper `print "a+b=@"` | Les caractères tapés sur le PC s'affichent à l'identique | 🟡 automatisé AZERTY et ROM française (SYS-HYP-002), ponctuation AZERTY avec l'agencement détecté (INT-011). Anomalie de l'utilisateur corrigée : « . » et « ; » donnaient des chevrons, parce que l'agencement par défaut était `us` ; il est maintenant `auto` (détecté par SDL). Seconde anomalie corrigée : Maj + « ; » et Maj + « : » donnaient « > » et « ? », parce que le firmware lit SHIFT avec une trame de retard ; le SHIFT forcé précède maintenant la touche (CD-KBD-004, toute la ponctuation AZERTY vérifiée par SYS-HYP-002). Troisième anomalie corrigée : le pavé numérique ignorait Verr Num et ses touches `+ - * /` ne donnaient rien ; il suit maintenant Verr Num (éteint : curseurs, 5 = COPY) et ses opérateurs donnent leur caractère (CD-KBD-008). QWERTZ et UK à essayer |
| REC-HYP-005 | EX-HYP-005 | Menu Vidéo : moniteur vert, scanlines, taille ×2, plein écran | Image verte, lignes alternées assombries ; fenêtre doublée ; plein écran aux bonnes proportions | 🟡 taille et plein écran automatisés (INT-013, lancements réels sans erreur) ; essai interactif à faire. Plein écran du Pi : feuille de route |
| REC-HYP-006 | EX-HYP-006 | Changer un réglage (menu ou F11), quitter, relancer `cpcrpi-desktop` sans option | Modèle, médias, mode clavier et réglages retrouvés, sans avoir à sauver | 🟡 automatisé (INT-010, INT-012 : enregistrement automatique, symbolique par défaut) ; essai interactif à faire |
| REC-PLT-001 | EX-PLT-001 | Démarrer le Pi 4 avec l'image SD | Écran BASIC affiché en HDMI | ⬜ phase 6-7 |

_Les autres procédures sont ajoutées au démarrage de la phase qui les concerne._

## Points ouverts

- ~~Phase 2 : après `border 6:paper 2:ink 1,24:mode 0`, une partie du texte saisi s'affiche sur fond pen 2.~~ **Clos en phase 3** : la même séquence sous MAME (driver cpc6128, ROMs identiques) donne exactement le même écran (fonds pen 2 de même longueur, bordure et curseur). C'est le comportement du firmware.
- Phase 3 : le FDC ne simule pas les délais de rotation ni de transfert (CD-FDC-010). Des protections de disques qui mesurent ces délais pourront échouer ; à traiter quand des images DSK protégées seront disponibles.
- Phase 4 : dans Burnin' Rubber, le chronomètre « LAP » affiché à l'arrêt diffère de MAME 10 s après le départ (0.03.2 contre 0.09.4), puis les deux affichent environ 12 s 10 s plus tard. Ce compteur n'avance pas en temps réel (il tourne voiture arrêtée) ; l'écart n'est pas expliqué. À revoir avec des tests ASIC de référence (interruptions raster et DMA), quand il y en aura dans `media/`.
- Phase 4 : la cartouche système fournie est la version française (f4) : clavier AZERTY, chiffres avec SHIFT. L'agencement du clavier hôte se réglera dans l'hyperviseur (phase 5).
- Phase 3 : l'option turbo de chargement cassette (EX-EMU-006) est reportée à la phase 5 (réglage de l'hyperviseur).
