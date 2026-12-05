# CD-KMP / CD-DSK — Clavier hôte et frontal desktop

Architecture : AR-HYP (correspondance clavier), AR-DSK. Exigences : EX-HYP-004 (en partie), EX-CTR-003.

## Correspondance clavier positionnelle (`crates/hypervisor/src/keymap.rs`)

Les codes de touche de l'hôte sont des **usages HID** (page 0x07). SDL les utilise tels quels
(`SDL_Scancode`), et le pilote USB du Pi les recevra directement : la table sert donc aux deux.

| ID | Élément | Test |
|---|---|---|
| CD-KMP-001 | Mode positionnel : chaque touche du PC donne la touche CPC située au même endroit sur le clavier UK du 6128, quel que soit l'agencement de l'hôte (AZERTY, QWERTY ou QWERTZ). | `positional_letters_and_digits` |
| CD-KMP-002 | Rangée des chiffres : Échap → ESC, `-` → `-`, `=` → `^`, Retour arrière → DEL. Rangée 2 : `[` → `@` et `]` → `[`. Rangée 3 : `;` → `:`, `'` → `;`, `#` (ISO) et `\` → `]`. Rangée 4 : `\` ISO (0x64) → `\` du CPC. | `positional_punctuation` |
| CD-KMP-003 | Touches spéciales : Entrée → RETURN, Entrée du pavé → ENTER, Ctrl → CONTROL, Alt gauche → COPY, Fin → COPY, Suppr → CLR, flèches → curseurs, pavé 0-9 → f0-f9 (les touches F du PC sont des raccourcis de l'hyperviseur, CD-HOT-001), point du pavé → f. (Verr Num allumé ; Verr Num éteint et opérateurs du pavé : CD-KBD-008). | `special_keys` |
| CD-KMP-004 | F1 à F12 sont réservées à l'hyperviseur (raccourcis CD-HOT, F11 : mode clavier CD-KBD-009, F12 : menu) et ne correspondent à aucune touche CPC. | `special_keys` |
| CD-KMP-005 | Le mode symbolique (le caractère tapé sur l'hôte donne le même caractère sur le CPC) : voir CD-KBD-004 dans [hyperviseur.md](hyperviseur.md). | — |

## Frontal desktop (`hosts/desktop`)

| ID | Élément | Vérification |
|---|---|---|
| CD-DSK-001 | Ligne de commande : `rusty-cpc [464|664|6128] [--media DIR]`. Les ROMs sont lues dans `DIR/roms/` (`cpc<modèle>.rom`, `amsdos.rom`). Une archive `.zip` passée à `--disk`, `--disk-b`, `--tape`, `--sna`, `--cart` ou `--rom` est remplacée par sa première entrée du type (CD-VFS-005). | Recette REC-EMU-001 |
| CD-DSK-002 | Fenêtre SDL2 avec une texture 768 × 560 (image doublée par la session, CD-UI-003), mise à l'échelle avec bandes noires. | Recette |
| CD-DSK-003 | Audio : file SDL en i16 stéréo à 44,1 kHz, tampon de 1024 échantillons ; réserve et compensation de dérive par la session (CD-SES-009). | SYS-AUD-002 |
| CD-DSK-004 | Cadence : une trame CPC toutes les 19,968 ms, mesurée à l'horloge de l'hôte ; si `Session::audio_low()`, la trame suivante est émulée sans attendre (5 au plus d'affilée) et l'échéance est recalée. | SYS-AUD-002 |
| CD-DSK-006 | Options de test : `--frames N` quitte après N trames, `--dump F.ppm` enregistre la dernière image en PPM, `--type TEXTE` tape le texte après le démarrage. Elles servent à une vérification sans affichage (`SDL_VIDEODRIVER=dummy`). | Test de fumée |
| CD-DSK-007 | Médias en ligne de commande (phase 3) : `--disk F` (ou `--disk-a`) et `--disk-b F` pour les lecteurs A: et B: (DSK ou EDSK), `--tape F` pour une cassette CDT/TZX (insérée en lecture, le moteur reste piloté par le CPC), `--sna F` pour restaurer un snapshot au démarrage. Le rembobinage est dans le menu F12 (CD-DSK-012). | Test de fumée |
| CD-DSK-008 | À la sortie, un disque modifié est réécrit en EDSK dans son fichier ; `--save-sna F` enregistre un snapshot v2 de l'état final. | Test de fumée |
| CD-DSK-009 | Plus (phase 4) : modèles `464+` et `6128+` ; `--cart F.cpr` choisit la cartouche, par défaut `DIR/cartridges/AmstradPlus.f4.cpr`. Les touches f1-f9 du CPC (menu de la cartouche) sont sur le pavé numérique du PC, Verr Num allumé (CD-KBD-008) ; les touches F du PC sont des raccourcis (CD-HOT). | Test de fumée |
| CD-DSK-010 | `--rom F.rom` : ROM OS + BASIC de 32 Ko à la place de `DIR/roms/cpc<modèle>.rom` (versions nationales). | Test de fumée |
| CD-DSK-005 | En phase 2, provisoirement : F12 met en pause ou relance, F11 fait un reset, la fermeture de la fenêtre quitte. Les menus de l'hyperviseur arriveront en phase 5. | Recette |

## Tests système du frontal

| ID | Description |
|---|---|
| SYS-AUD-002 | Mesure en conditions réelles (outil de diagnostic `audiolog`, Batman Forever, 90 s, puis 40 s avec tous les cœurs chargés) : la file audio n'est jamais vide après le démarrage et reste au-dessus de 20 ms ; aucun son jeté. Avant correction : réserve moyenne 22 ms, vide toutes les 5 s sous charge. Après (2026-12-05, PipeWire, 12 cœurs) : réserve établie à 60 ms (minimum 38 ms au repos), sous charge minimum 25,9 ms après 5 s, aucune file vide, aucun son jeté ✅. |
