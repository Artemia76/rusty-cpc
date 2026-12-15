# CD-MEM / CD-MAC — Mémoire et machine (`memory.rs`, `machine.rs`)

Architecture : AR-MEM, AR-MAC. Spécifications : SP-MAC-001 à 005, SP-TIM-001, SP-TIM-003, SP-TIM-004, SP-VID-001.

## Mémoire

| ID | Élément | Test |
|---|---|---|
| CD-MEM-001 | La RAM est découpée en blocs de 16 Ko : les blocs 0 à 3 forment la RAM de base, les blocs 4 et suivants les extensions (64 Ko par banque). | `ram_sizes` |
| CD-MEM-002 | Configurations C0 à C7 pour les pages 0-3 : C0 = 0,1,2,3 ; C1 = 0,1,2,7 ; C2 = 4,5,6,7 ; C3 = 0,3,2,7 ; C4 = 0,4,2,3 ; C5 = 0,5,2,3 ; C6 = 0,6,2,3 ; C7 = 0,7,2,3. Les blocs 4 à 7 désignent la banque d'extension b (bits 5-3), prise modulo le nombre de banques. La PAL du 6128 n'a qu'une banque et ignore donc les bits de banque. Sans extension (464, 664), la mémoire reste en C0. | `banking_configs` |
| CD-MEM-003 | En lecture, la ROM basse recouvre `&0000-&3FFF` et la ROM haute `&C000-&FFFF` lorsqu'elles sont actives. Les écritures vont toujours en RAM, à travers le banking. | `rom_overlay_and_write_through` |
| CD-MEM-004 | Le port `&DFxx` (A13 = 0) choisit la ROM haute. Si le slot demandé est vide, c'est la ROM 0 (BASIC) qui est sélectionnée. | `upper_rom_select_fallback` |
| CD-MEM-005 | La vidéo lit toujours directement les blocs 0 à 3, sans passer par le banking. | `video_reads_base_ram` |

## Machine

| ID | Élément | Test |
|---|---|---|
| CD-MAC-001 | Modèles 464, 664 et 6128. Profil de chacun : RAM (64 ou 128 Ko), type de CRTC (0, 0 ou 1), FDC présent ou non, ROMs (32 Ko découpées en OS et BASIC ; AMSDOS en slot 7). | `model_profiles` |
| CD-MAC-002 | Décodage des E/S en écriture (plusieurs puces peuvent être sélectionnées à la fois). GA si A15=0 et A14=1, PAL RAM si A15=0 et bits 7-6 = 11 (modèle 128 Ko), CRTC si A14=0, ROM haute si A13=0, PPI si A11=0, FDC si A10=0 et A7=0. En lecture : CRTC (A14=0), PPI (A11=0), FDC ; 0xFF par défaut. | INT-001, INT-003 |
| CD-MAC-003 | Le temps est piloté par le Z80, qui fonctionne avec `cpc_waits`. Les puces sont avancées par pas de 1 µs jusqu'à `t/4` après chaque instruction, et avant chaque E/S datée (rattrapage). | INT-002, INT-004 |
| CD-MAC-004 | À chaque µs : un pas du CRTC, puis les fronts HSYNC et VSYNC sont transmis au GA et au PPI, puis le GA produit 16 pixels (en résolution mode 2) à la position du faisceau. Le PSG avance d'un tic tous les 8 µs. | INT-002 |
| CD-MAC-005 | Moniteur : la position horizontale revient à 0 au début de la ligne du moniteur (HSYNC lissée par le volant, CD-MAC-012) et la position verticale au début de VSYNC (ou après 320 lignes sans VSYNC). Fenêtre visible : 48 caractères × 280 lignes (768 × 280 pixels), à partir de 14 µs après HSYNC et 32 lignes après VSYNC. Bordure ou zone affichée selon DISP ; noir pendant les synchros. | `frame_geometry` |
| CD-MAC-006 | Une trame se termine au début de VSYNC. `run_frame()` exécute jusqu'à la fin de la trame, avec une limite de 40 000 µs ; `start_frame()` et `run_until(instant)` permettent de l'exécuter par morceaux (CD-SES-014). | INT-002 |
| CD-MAC-007 | /INT du Z80 = sortie du GA, mise à jour après chaque instruction. Lors de l'INTA, la machine rattrape le temps puis acquitte le GA. | INT-002 |
| CD-MAC-008 | FDC provisoire (phase 2) : le registre d'état principal `&FB7E` renvoie 0x80 (prêt), les écritures sont ignorées. Le vrai FDC arrive en phase 3. | `model_profiles` |
| CD-MAC-009 | API clavier : `key(line, bit, pressed)`. | INT-003 |
| CD-MAC-010 | Table caractère → touche du clavier CPC (UK), avec Shift si nécessaire, pour la saisie automatique (tests, collage de texte depuis l'hyperviseur). | `char_to_key_table` |
| CD-MAC-011 | Lecture du texte affiché (outil de test) : les cellules de 8 × 8 pixels sont comparées à la police de la ROM basse (`&3800`), pour les modes 1 et 2. | SYS-MAC-003 |
| CD-MAC-012 | Volant horizontal du moniteur (`monitor.rs`) : le moniteur ne se cale pas instantanément sur la HSYNC ; son oscillateur de ligne (période 64 µs) corrige à chaque HSYNC une fraction k = 2/9 de l'écart entre la HSYNC reçue et celle qu'il attendait (calcul au 1/256 de pixel ; écart de moins d'1/16 de pixel annulé). La position horizontale d'affichage (CD-MAC-005) part du début de ligne du moniteur et non plus de la HSYNC : un changement durable de R2 décale l'image progressivement sur quelques lignes, et une HSYNC qui alterne d'un caractère d'une ligne à l'autre ne décale chaque ligne que d'une fraction de pixel. C'est ce que fait le « Mode R » (démo Batman Forever : R2 alterné à chaque ligne, phase inversée d'une trame à l'autre) pour décaler les deux trames d'un demi-pixel de mode 0 l'une par rapport à l'autre (entrelacement horizontal) : k est choisi pour donner ce demi-pixel (écart crête à crête de 2 pixels mode 2 pour une alternance de 16 pixels). Les décalages fractionnaires sont arrondis au pixel mode 2. | `monitor_flywheel`, SYS-VID-001 |

## Tests système

| ID | Description |
|---|---|
| SYS-VID-001 | Démo Batman Forever (`media/disks/`, ignoré si absente ; long, lancé à la main par `--ignored`) : dans le passage « H Interlaced Screen » (Mode R), deux trames successives sont décalées l'une par rapport à l'autre d'une fraction de caractère (pas d'un caractère entier), et deux lignes voisines d'une même trame ne diffèrent que d'un décalage d'au plus 2 pixels mode 2. |
| SYS-VID-003 | Amiga Demo 4 (`media/disks/`, ignoré si absente ; lancé à la main par `--ignored`) : R6 relevé pendant la VSYNC, en cours de trame CRTC ; au-dessus de l'image, la barre de raster occupe toute la largeur, sans reste du texte défilant. La démo attend le niveau de la VSYNC et non son front : si son test tombe pendant la VSYNC, elle se décale d'une interruption et s'affiche mal. MAME fait de même avec les mêmes instants de départ. Le départ reste donc possible, mais rare, comme sur une vraie machine, depuis que les touches arrivent à leur instant réel (CD-SES-014). |
| SYS-VID-004 | Amiga Demo 4 (même départ que SYS-VID-003) : une seconde après le départ, avant le texte défilant, sous l'image, les carrés du damier commencent au même endroit sur chaque ligne, qu'ils viennent de la mémoire vidéo (2 lignes en mode 0, 4 en mode 2) ou de l'encre 0 changée toutes les 4 µs (CD-GA-005, CD-GA-011, CD-GA-012). |
