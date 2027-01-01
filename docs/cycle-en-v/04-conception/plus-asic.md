# CD-ASIC / CD-PLS — CPC 464+ et 6128+ (`asic.rs`, `memory.rs`, `machine.rs`, `cpr.rs`)

Architecture : AR-ASIC, AR-MEM, AR-MAC, AR-FMT. Exigence : EX-EMU-002. Spécification : SP-MAC-006, SP-PLS-001 à 004.

Références consultées (sans reprise de code) : documentation « Arnold V » de l'ASIC, telle que rapportée
par les commentaires du pilote Amstrad de MAME (`src/mame/amstrad/amstrad_m.cpp`), et le comportement
observé de MAME (`cpc6128p`) pour la recette.

## Cartouches CPR (`crates/cpc-formats/src/cpr.rs`)

| ID | Élément | Test |
|---|---|---|
| CD-FMT-030 | Conteneur RIFF : « RIFF », taille, « AMS! », puis des blocs (identifiant de 4 octets, taille LE sur 32 bits, données, complétées à une taille paire). Les blocs « cbNN » (NN décimal, 00 à 31) sont les pages de 16 Ko de la cartouche ; les autres blocs (« fmt  »…) sont ignorés. Une page plus courte est complétée par &FF ; une page absente aussi. | `parse_riff_pages` |
| CD-FMT-031 | Un binaire brut dont la taille est un multiple de 16 Ko (1 à 32 pages) est accepté comme cartouche. Tout autre contenu donne `BadMagic` ou `Truncated`. | `parse_raw_and_errors` |

## ASIC (`crates/cpc-core/src/asic.rs`)

| ID | Élément | Test |
|---|---|---|
| CD-ASIC-001 | Verrou : les octets écrits sur le port de sélection CRTC (&BCxx) sont suivis. Une valeur non nulle suivie de &00 synchronise le détecteur ; il attend ensuite &FF &77 &B3 &51 &A8 &D4 &62 &39 &9C &46 &2B &15 &8A &CD. L'octet suivant déverrouille l'ASIC s'il vaut &EE, le verrouille sinon. Un octet inattendu au milieu de la séquence la fait échouer. | `unlock_and_lock_sequence` |
| CD-ASIC-002 | RMR2 : une écriture Gate Array dont les bits 7-5 valent 101, ASIC déverrouillé, est prise par l'ASIC et non par le registre de mode. Bits 2-0 : page de cartouche de la ROM basse (0-7). Bits 4-3 : position de la ROM basse (00 : &0000, 01 : &4000, 10 : &8000, 11 : &0000 et page des registres ASIC visible en &4000-&7FFF). ASIC verrouillé, la ROM basse est la page 0 en &0000. | `rmr2_decoding` |
| CD-ASIC-003 | Page des registres (&4000-&7FFF), lecture et écriture, à la place de la RAM : données des sprites en &4000 + 256·n (16 × 16 pixels, seuls les 4 bits bas sont gardés) ; attributs en &6000 + 8·n (X sur 16 bits LE, Y sur 16 bits LE, zoom : bits 3-2 X, 1-0 Y, 00 = caché, 01 = ×1, 10 = ×2, 11 = ×4) ; palette en &6400 + 2·i ; PRI &6800, SPLT &6801, SSA &6802 (haut) et &6803 (bas), SSCR &6804, IVR &6805 ; entrées analogiques &6808-&680F en lecture (&3F, et 0 en &680D/&680F) ; DMA en &6C00 + 4·c (adresse LE, prescaler) ; DCSR en &6C0F. Les autres octets se relisent tels qu'écrits. | `register_page_masks` |
| CD-ASIC-004 | Palette 12 bits : entrée i (0-15 pens, 16 bordure, 17-31 couleurs 1-15 des sprites) ; octet pair : rouge (bits 7-4) et bleu (bits 3-0) ; octet impair : vert (bits 3-0, les bits hauts sont ignorés). Chaque composante c donne c × 17 sur 8 bits. Une écriture d'encre du Gate Array (pen ou bordure) met aussi à jour l'entrée correspondante, avec les niveaux 0, 6 et F pour 0 %, 50 % et 100 %. | `palette_and_ga_ink` |
| CD-ASIC-005 | Sprites : coordonnées relatives au premier pixel de la zone affichée (X en pixels mode 2, Y en lignes depuis la première ligne affichée de la trame). Le pixel (x, y) d'un sprite agrandi (mx, my) est la donnée (y − Y)/my × 16 + (x − X)/mx. La couleur 0 est transparente. Le sprite 0 est au-dessus de tous les autres. Les sprites ne sont visibles que dans la zone affichée (pas dans la bordure). | `sprite_overlay` |
| CD-ASIC-006 | Interruption raster programmable : si PRI ≠ 0 et ASIC déverrouillé, les interruptions des 52 lignes du Gate Array sont supprimées (son compteur continue de tourner) ; à la fin de la HSYNC de la ligne PRI (lignes comptées depuis la première ligne affichée), une interruption est levée et le bit 5 du compteur R52 est remis à 0. | INT-007 |
| CD-ASIC-007 | Acquittement : le vecteur IM2 est (IVR & &F8) \| cause, avec cause 6 pour une interruption raster (ou du Gate Array) et 2·c pour le canal DMA c. Priorité : raster, puis DMA 0, 1, 2. Une interruption DMA est effacée à l'acquittement si le bit 0 d'IVR vaut 0, sinon seulement par DCSR. DCSR en lecture : bits 0-2 canaux actifs, bit 6 − c interruption du canal c, bit 7 dernier acquittement d'origine raster. En écriture : bits 0-2 activation, un 1 en bit 6 − c efface l'interruption du canal c. | `interrupt_vectors_and_dcsr` |
| CD-ASIC-008 | DMA son : à chaque fin de HSYNC, chaque canal actif exécute une instruction de 16 bits lue en RAM de base (adresse paire) : `0RDD` écrit DD dans le registre R du PSG (le registre sélectionné par le CPU est préservé) ; `1nnn` pause de n × (prescaler + 1) lignes ; `2nnn` début de boucle (le corps, jusqu'au LOOP, s'exécute n + 1 fois, comme dans MAME) ; `4xxx` contrôle, combinable : bit 0 LOOP (retour au début de boucle tant qu'il reste des répétitions), bit 4 INT (interruption du canal), bit 5 STOP (le canal s'arrête). | `dma_program` |
| CD-ASIC-009 | Écran partagé : si SPLT ≠ 0, au début de l'affichage de la ligne SPLT + 1, l'adresse vidéo repart de SSA : MA affiché = MA du CRTC − MA au début du partage + SSA, jusqu'à la fin de la trame. | INT-008 |
| CD-ASIC-010 | Défilement fin (SSCR) : bits 3-0, retard horizontal en pixels mode 2 (l'image est décalée à droite ; les pixels de tête prennent la couleur de la bordure) ; bits 6-4, ajoutés au compteur de ligne RA (au-delà de 7, l'adresse passe à la rangée suivante : MA + R1) ; bit 7, le premier caractère (16 pixels) de chaque ligne affichée est remplacé par la bordure. | INT-008 |

## Mémoire et machine

| ID | Élément | Test |
|---|---|---|
| CD-MEM-010 | Plus : les ROMs viennent de la cartouche. ROM basse : page choisie par RMR2, à la position choisie par RMR2 (CD-ASIC-002), toujours soumise au bit « ROM basse » du Gate Array. ROM haute (&DFxx) : une valeur de &80 à &9F choisit la page (valeur − &80) modulo le nombre de pages ; 7 choisit la page 3 (AMSDOS) ; toute autre valeur la page 1 (BASIC). | `plus_rom_mapping` |
| CD-MEM-011 | Plus : ROMs d'extension sur le connecteur d'extension 50 broches, qui amène ROMDIS (broche 42) et /ROMEN (broche 41) à l'ASIC (manuel de service des Plus, p. 8, JD101). Une carte de ROMs reconnaît son numéro dans l'octet entier écrit en &DFxx (0 à 15) et coupe la ROM haute de la cartouche par ROMDIS : la ROM du slot remplace la page de cartouche pour ce numéro, BASIC (0) et AMSDOS (7) compris si le slot est occupé ; les valeurs &80 à &9F restent des pages de cartouche. Même comportement dans MAME (`enumerate_roms`, `amstrad_setUpperRom`). Le firmware de la cartouche système cherche les ROMs d'arrière-plan dans les slots 0 à 15 (Maxam en slot 6 s'annonce au démarrage du BASIC, 464 Plus et 6128 Plus). | `plus_rom_mapping`, INT-016 |
| CD-PLS-001 | Modèles `Cpc464Plus` (64 Ko, cassette) et `Cpc6128Plus` (128 Ko, FDC), CRTC de type 3. `Roms` reçoit la cartouche ; les ROMs `os_basic` et `amsdos` sont ignorées sur un Plus. | `model_profiles` |
| CD-PLS-002 | Câblage : port &BCxx vers le détecteur de verrou ; écritures Gate Array vers RMR2 ou vers l'encre de l'ASIC ; page des registres ASIC prioritaire sur la RAM en &4000-&7FFF ; ligne d'interruption = Gate Array ou ASIC ; écritures DMA vers le PSG. | INT-007 |
| CD-PLS-003 | Rendu Plus : couleurs de la palette ASIC, partage d'écran, défilement fin et sprites, puis bordure à la couleur de l'entrée 16. Comme sur CPC, un changement de palette prend effet à mi-caractère (CD-GA-011) et le mode 2 sort un pixel plus tôt (CD-GA-012). | INT-008, INT-004, INT-030 |
| CD-PLS-004 | Limites de la phase 4 : l'état de l'ASIC n'est pas dans les snapshots (SNA v2) ; le GX4000 (sans clavier) n'est pas un modèle séparé ; les timings fins du CRTC de type 3 suivent le type 0. | — |

## Tests d'intégration et système

| ID | Description |
|---|---|
| INT-007 | Programme Z80 écrit à la main : déverrouillage par &BCxx, RMR2 = &B8, PRI = 100, IM 2 avec IVR = &50 : une seule interruption par trame, à la ligne 100, avec le vecteur &56 ; puis PRI = 0 : retour à 6 interruptions par trame. |
| INT-008 | Rendu : un sprite ×2 placé en (32, 8) apparaît au bon endroit du framebuffer et au-dessus du texte ; un partage d'écran à la ligne 50 affiche une autre zone mémoire ; un retard horizontal de 4 pixels décale l'image de 4 pixels. |
| SYS-PLS-001 | 6128+ avec la cartouche système : le menu de la cartouche s'affiche ; f1 (après initialisation du menu) donne le BASIC et `Ready` ; `PRINT 7 XOR 5` affiche 2 (la cartouche f4 est française : saisie AZERTY, chiffres avec SHIFT). Ignoré si la cartouche est absente. |
| SYS-PLS-002 | Même chose sur 464+. |
| SYS-PLS-003 | 6128+ avec la cartouche anglaise `AmstradPlus.v4.cpr` (v4) : menu, BASIC, `PRINT 9 XOR 11` affiche 2 (saisie QWERTY). |
