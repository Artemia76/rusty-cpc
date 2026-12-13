# CD-FDC / CD-TAP / CD-SNA — Lecteurs et snapshots (`fdc.rs`, `tape.rs`, `snapshot.rs`)

Architecture : AR-FDC, AR-MAC. Exigences : EX-EMU-005, EX-EMU-006, EX-EMU-007.

## FDC µPD765A (`crates/cpc-core/src/fdc.rs`)

Ports : `&FA7E` moteur (bit 0, en écriture) ; `&FB7E` registre d'état principal (MSR, en lecture) ; `&FB7F` données.
La ligne TC n'est pas câblée sur le CPC : une lecture ou une écriture s'arrête toujours sur une erreur
« fin de cylindre » une fois EOT atteint, et AMSDOS s'y attend.

| ID | Élément | Test |
|---|---|---|
| CD-FDC-001 | Trois phases : commande (le CPU écrit), exécution (transfert octet par octet, EXM=1), résultat (le CPU lit). MSR : bit 7 RQM, bit 6 DIO (FDC vers CPU), bit 5 EXM, bit 4 CB (occupé), bits 0-1 lecteurs en déplacement. | `msr_phases` |
| CD-FDC-002 | Longueur de chaque commande (bits 0-4 du premier octet). Read Data 06 et Write Data 05 : 9 octets ; Read Deleted 0C et Write Deleted 09 : 9 ; Read Track 02 : 9 ; Read ID 0A : 2 ; Format 0D : 6 ; Recalibrate 07 : 2 ; Seek 0F : 3 ; Sense Interrupt 08 : 1 ; Sense Drive 04 : 2 ; Specify 03 : 3. Tout autre code est invalide et renvoie ST0 = &80. | `command_lengths_and_invalid` |
| CD-FDC-003 | Seek et Recalibrate : la tête est placée immédiatement (de 0 à 79), et une interruption reste en attente. Sense Interrupt renvoie ST0 = &20 \| lecteur (fin de seek) et PCN, ou ST0 = &80 si rien n'est en attente. Sans disque : ST0 = &28 \| lecteur (seek terminé, non prêt). | `seek_and_sense_interrupt` |
| CD-FDC-004 | Read Data : le secteur dont l'ID vaut R est cherché sur la piste et la face courantes ; ses octets sont transférés, puis R augmente jusqu'à EOT. Fin normale à EOT : ST0 = &40, ST1 = &80 (EN), et le résultat contient C+1, H, R=1, N. Secteur introuvable : ST0 = &40, ST1 = &04 (ND). ST1 et ST2 de la fiche EDSK sont recopiés (protections) ; une erreur de données (ST2 bit 5) arrête le transfert après le secteur. | `read_data_until_eot`, `read_sector_not_found` |
| CD-FDC-005 | Secteur faible (plusieurs copies) : chaque lecture renvoie la copie suivante. | `weak_sector_rotation` |
| CD-FDC-006 | Write Data : les octets reçus sont écrits dans le secteur et le disque est marqué modifié. Sur disque protégé : ST0 = &40, ST1 = &02 (NW). | `write_data_and_protect` |
| CD-FDC-007 | Read ID : ID du prochain secteur sous la tête (rotation à chaque appel). Piste non formatée : ST1 = &01 (MA). | `read_id_rotation` |
| CD-FDC-008 | Format Track : SC fiches de 4 octets (C, H, R, N) ; la piste est recréée et remplie de l'octet de remplissage. | `format_track` |
| CD-FDC-009 | Sense Drive Status renvoie ST3 : bit 5 prêt (disque présent), bit 4 piste 0, bit 3 double face, bit 6 protection en écriture. | `sense_drive_status` |
| CD-FDC-010 | Simplification de phase 3 : les données sont disponibles sans délai (pas de dépassement de vitesse ni de timing de rotation). Le timing exact sera traité si des protections l'exigent. | — |

## Cassette (`crates/cpc-core/src/tape.rs`)

| ID | Élément | Test |
|---|---|---|
| CD-TAP-001 | Le lecteur parcourt la liste d'impulsions issue de `tzx`, et n'avance que si le moteur est en marche (PPI port C bit 4) et le lecteur sur « lecture ». | `advances_only_with_motor` |
| CD-TAP-002 | Conversion de temps : 1 µs du CPC = 3,5 T-states Spectrum. On compte en demi-T-states (7 par µs), pour une précision exacte et sans dérive. | `pulse_timing_exact` |
| CD-TAP-003 | Le niveau courant est lu sur le PPI port B bit 7. | INT-005 |
| CD-TAP-005 | Son de la cassette (tous les modèles : platine intégrée du 464 et du 464 Plus, lecteur externe des autres ; réglage `tape_sound`) : pendant que le moteur tourne, le niveau numérisé lu (port B bit 7), ou le niveau écrit (port C bit 5), est envoyé à l'entrée « diaphonie » du PSG (CD-PSG-009). Origine : dans la platine du 464, le comparateur de lecture (IC302 LA6324, broche 8) et l'ampli d'enregistrement partagent la puce et l'alimentation du tampon audio (IC302 broches 12-14) placé avant le volume VR301 et l'ampli LA4140 ; la carte mère ne mélange aucun signal cassette au son (R114-R116 : voies A, B, C seules). Niveau réel non documenté : choisi faible, à valider à l'oreille (REC-EMU-006). | `tape_crosstalk` |
| CD-TAP-006 | Enregistrement (touches REC et PLAY) : la bande est effacée après la position courante (pas de réenregistrement partiel), puis chaque marche du moteur ouvre un bloc ; le niveau écrit par le CPC (port C bit 5) est mesuré à la µs et chaque niveau tenu devient une impulsion (µs × 3,5 = T-states Spectrum, la demi-T restante reportée sur la suivante). Moteur arrêté : la bande ne défile pas, rien n'est enregistré. STOP, PLAY seule ou le rembobinage terminent l'enregistrement. PLAY est sans effet sur une bande vierge. | `records_written_levels`, SYS-MED-006 |
| CD-TAP-004 | Commandes : play, stop, rembobinage au début ou à un bloc, position (index du bloc). | `rewind_to_block` |

## Machine et snapshots

| ID | Élément | Test |
|---|---|---|
| CD-MAC-012 | `insert_disk(drive, Disk)`, `eject_disk(drive) -> Option<Disk>` (pour sauvegarder les modifications), `insert_tape(Tape)`. Le FDC réel remplace le FDC provisoire (CD-MAC-008 retiré). | INT-006, SYS-MED-001 |
| CD-SNA-001 | `snapshot() -> SnaState` et `restore(&SnaState)` : registres Z80, GA (encres, mode, ROMs, configuration RAM), CRTC, ROM haute, PPI, PSG et RAM de base plus l'extension de 64 Ko. Les compteurs internes du CRTC et R52 ne sont pas dans le format v2 : ils repartent de 0. | `snapshot_round_trip` |

## Tests d'intégration et système ajoutés

| ID | Description |
|---|---|
| INT-005 | Une impulsion de la cassette est vue par le CPU sur le port &F5xx, bit 7, avec le moteur en marche. |
| INT-006 | Séquence AMSDOS d'Read Data, écrite à la main en Z80 et exécutée via les ports &FB7E/&FB7F, sur un disque construit en mémoire. |
| SYS-MED-001 | 6128 et disque DATA vierge : `SAVE "TEST"`, `CAT` qui liste TEST.BAS, `NEW`, `LOAD "TEST"`, `LIST` qui affiche le programme. Le disque éjecté puis relu en EDSK contient le fichier. |
| SYS-MED-002 | 464 et cassette Sapiens : `RUN"`, une touche, puis le chargement va jusqu'au démarrage du jeu (l'écran sort du BASIC). Ignoré si le fichier est absent. |
| SYS-MED-005 | 464 et cassette protégée Speedlock 2 (Never Ending Story) : `RUN"`, une touche, puis le chargeur rapide lit tous ses blocs (le moteur tourne jusqu'à la fin de la bande, sans retour au BASIC). Ignoré si le fichier est absent. |
| SYS-MED-006 | 464 et cassette vierge : `SAVE"t"`, REC + PLAY à l'invite, une touche ; la bande enregistrée est écrite en CDT (CD-FMT-017), relue par `parse`, puis `LOAD"t"` et `LIST` redonnent le programme. |
| SYS-MED-007 | 464 et cassette incluse « Welcome to Amsoft » : `RUN"`, une touche ; la face A se charge en entier (moteur arrêté 5 s, au plus 30 000 trames) et lance la démo graphique (pas de Ready ni d'erreur, au moins 3 couleurs) ; la face B affiche l'initiation au clavier. |
| SYS-MED-004 | Jeux du commerce sur disquette (Sorcery, Chip's Challenge) sur 6128 : après `RUN"`, le jeu quitte le BASIC sans message d'erreur disque. Ignoré si les fichiers sont absents. |
| SYS-MED-003 | Snapshot : un programme BASIC est sauvegardé en SNA puis restauré dans une machine neuve, et `LIST` l'affiche. |
