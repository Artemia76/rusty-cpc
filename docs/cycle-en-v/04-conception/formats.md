# CD-FMT — Formats de médias (`crates/cpc-formats`)

Architecture : AR-FMT. Exigences : EX-EMU-005, EX-EMU-006, EX-EMU-007.
Règle : `cpc-formats` ne dépend pas de `cpc-core`. Il convertit des octets en structures, et des structures en octets.

## DSK / EDSK (`dsk.rs`)

| ID | Élément | Test |
|---|---|---|
| CD-FMT-001 | Lecture du DSK standard. En-tête « MV - CPC » ; pistes (0x30), faces (0x31), taille de piste en 16 bits LE (0x32) ; pistes à partir de 0x100. La taille d'un secteur vaut 128 << N, et vaut 0x1800 si N ≥ 6. | `parse_standard` |
| CD-FMT-002 | Lecture de l'EDSK. En-tête « EXTENDED » ; table des tailles de piste (octet de poids fort, à partir de 0x34), où 0 = piste non formatée. La longueur réelle de chaque secteur se lit dans sa fiche ; si elle vaut un multiple de la taille nominale, le secteur contient plusieurs copies (secteur faible). | `parse_extended_weak` |
| CD-FMT-003 | Bloc « Track-Info » : piste (0x10), face (0x11), N (0x14), nombre de secteurs (0x15), GAP#3 (0x16), octet de remplissage (0x17). Fiches de secteurs de 8 octets à partir de 0x18 : C, H, R, N, ST1, ST2, longueur. Données à piste + 0x100. | `parse_standard`, `parse_extended_weak` |
| CD-FMT-004 | Écriture : toujours en EDSK. Le cycle lecture → écriture → lecture redonne un disque identique. | `edsk_round_trip` |
| CD-FMT-005 | Création de disques vierges : format DATA (40 pistes, 1 face, secteurs &C1-&C9 de 512 octets, remplissage &E5) et format SYSTEM (secteurs &41-&49). | `blank_formats` |
| CD-FMT-006 | Les fichiers tronqués ou corrompus renvoient une erreur, jamais un panic. | `corrupted_input` |

## TZX / CDT (`tzx.rs`)

Le fichier est compilé en une liste d'impulsions `(durée en T-states Spectrum à 3,5 MHz, niveau)`, avec l'index de début de chaque bloc pour le positionnement.

| ID | Élément | Test |
|---|---|---|
| CD-FMT-010 | En-tête « ZXTape!\x1A », puis version majeure 1. | `header` |
| CD-FMT-011 | Bloc 0x10 (vitesse standard) : pilote de 2168 T (8063 impulsions si l'octet de drapeau est < 128, 3223 sinon), synchro 667 puis 735, bits 855 / 1710 (deux impulsions par bit), pause en ms. | `standard_block_pulses` |
| CD-FMT-012 | Bloc 0x11 (turbo) : paramètres explicites, nombre de bits utiles dans le dernier octet, longueur sur 24 bits. | `turbo_block_pulses` |
| CD-FMT-013 | Blocs 0x12 (son pur), 0x13 (suite d'impulsions), 0x14 (données pures), 0x15 (enregistrement direct). | `pure_tone_and_pulses`, `direct_recording` |
| CD-FMT-014 | Bloc 0x20 : pause (niveau bas) ; une durée de 0 signifie « arrêt de la bande ». Comme le veut la norme TZX, une pause qui suit des impulsions commence par un front : 1 ms au niveau opposé à la dernière impulsion, puis niveau bas. Ce front termine la dernière impulsion, que les chargeurs rapides (Speedlock) mesurent jusqu'au front suivant. Une pause qui suit une pause reste au niveau bas. La pause nulle d'un bloc de données (0x10, 0x11, 0x14, 0x15) signifie « pas de pause » : le bloc suivant enchaîne et son premier front termine la dernière impulsion ; seul le bloc 0x20 de durée nulle arrête la bande. Bloc 0x2B : niveau du signal. Blocs 0x24 et 0x25 : boucle. | `pause_and_loop` |
| CD-FMT-015 | Blocs d'information sautés (0x30, 0x31, 0x32, 0x33, 0x35, 0x5A), ainsi que tout bloc inconnu dont la longueur est donnée sur 4 octets (0x18, 0x19). | `info_blocks_skipped` |
| CD-FMT-015b | Groupes (0x21 nom, 0x22 fin) : un groupe compte pour un seul bloc dans l'index des blocs (position « bloc n/N » et rembobinage), quel que soit le nombre de blocs de signal qu'il contient. | `info_blocks_skipped`, `write_roundtrip` |
| CD-FMT-016 | Fichier tronqué : erreur, sans panic. | `corrupted_input` |
| CD-FMT-017 | Écriture TZX 1.20 d'une cassette enregistrée : un groupe « Bloc n » par bloc ; dans un groupe, suites d'impulsions 0x13 (255 au plus, chacune précédée du niveau de départ en 0x2B) ; un niveau tenu plus de 65 535 T en enregistrement direct 0x15 (n échantillons égaux, écart d'arrondi < n T) ; un arrêt de bande en pause nulle 0x20. Bande vierge : l'en-tête seul. Relu par `parse`, le signal est le même (impulsions courtes exactes). | `write_roundtrip` |

## SNA (`sna.rs`)

Structure `SnaState` neutre (registres et octets bruts des puces) : c'est `cpc-core` qui la convertit vers et depuis la machine.

| ID | Élément | Test |
|---|---|---|
| CD-FMT-020 | Lecture des versions 1, 2 et 3 : en-tête « MV - SNA » ; registres Z80 (0x11-0x2D) ; Gate Array (pen 0x2E, encres 0x2F-0x3F, RMR 0x40, configuration RAM 0x41) ; CRTC (0x42-0x54) ; ROM haute (0x55) ; PPI (0x56-0x59) ; PSG (0x5A-0x6A) ; taille du dump en Ko (0x6B) ; version 2 : modèle (0x6D) ; mémoire à partir de 0x100. | `parse_v1_v2` |
| CD-FMT-021 | Version 3 : si la taille du dump est 0, la mémoire est dans des blocs « MEM0 » à « MEM8 », compressés en RLE (&E5 n v ; &E5 00 = &E5 littéral). | `parse_v3_mem_chunks` |
| CD-FMT-022 | Écriture en version 2 (format sans ambiguïté), avec dump non compressé de 64 ou 128 Ko. | `sna_round_trip` |

## CPR

Voir [plus-asic.md](plus-asic.md) : CD-FMT-030 et CD-FMT-031.

## ROM (`rom.rs`)

| ID | Élément | Test |
|---|---|---|
| CD-FMT-040 | En-tête AMSDOS : beaucoup de ROMs circulent sous la forme d'un fichier copié depuis une disquette, précédé de l'en-tête AMSDOS de 128 octets (ex. `maxam.rom` : 16 512 octets). L'en-tête est reconnu à sa somme de contrôle (octets 67-68 = somme des octets 0 à 66, sur 16 bits) et retiré ; sinon le fichier est pris tel quel. S'applique à toutes les ROMs lues par l'hyperviseur (OS, AMSDOS, slots d'extension). | `amsdos_header` |

## Archives ZIP (`zip.rs`)

Format : spécification APPNOTE de PKWARE. Décompression et compression « deflate » par `miniz_oxide` (`no_std` + `alloc`).

| ID | Élément | Test |
|---|---|---|
| CD-FMT-050 | Lecture du répertoire central : l'enregistrement de fin (signature `PK\5\6`) est cherché à partir de la fin, commentaire d'archive compris (64 Ko au plus) ; chaque entrée donne son nom (chemin complet, séparateur `/`), sa méthode, ses tailles, son CRC-32 et la position de son en-tête local. Les entrées dont le nom finit par `/` sont des dossiers. Archive invalide ou ZIP64 (valeurs à &FFFFFFFF) → erreur. | `zip_parse` |
| CD-FMT-051 | Extraction d'une entrée : méthode 0 (stockée) ou 8 (deflate) ; entrée chiffrée (bit 0 des drapeaux) ou autre méthode → `Unsupported` ; taille ou CRC-32 faux → `Corrupt`. | `zip_extract` |
| CD-FMT-052 | Réécriture : `Zip::replace(nom, données)` produit une nouvelle archive où l'entrée nommée (ajoutée si absente) est compressée en deflate ; les autres entrées sont recopiées telles quelles (données compressées inchangées), avec un répertoire central reconstruit. | `zip_replace` |
| CD-FMT-053 | Détection : un fichier commence par `PK\3\4` ou `PK\5\6` (archive vide). | `zip_parse` |
