# CD-PPI / CD-PSG — PPI 8255 et AY-3-8912 (`ppi.rs`, `psg.rs`)

Architecture : AR-PPI, AR-PSG. Spécifications : SP-INP-001, SP-INP-002, SP-AUD-001.

## PPI 8255

| ID | Élément | Test |
|---|---|---|
| CD-PPI-001 | Ports A, B, C et contrôle aux adresses `&F4xx`, `&F5xx`, `&F6xx` et `&F7xx` (A11 = 0 ; A9-A8 donnent le registre). | (machine) |
| CD-PPI-002 | Contrôle avec bit 7 = 1 : choix du mode et des directions (bit 4 : port A en entrée ; bit 1 : port B en entrée ; bits 3 et 0 : C haut et C bas en entrée). Les sorties sont remises à 0. | `mode_set_resets_outputs` |
| CD-PPI-003 | Contrôle avec bit 7 = 0 : mise à 1 ou à 0 d'un bit du port C (numéro du bit = bits 3-1, valeur = bit 0). | `port_c_bit_set_reset` |
| CD-PPI-004 | Port B en lecture : bit 0 = VSYNC, bits 1-3 = LK1-LK3 (fabricant, 7 pour Amstrad), bit 4 = LK4 (1 pour 50 Hz), bit 5 = /EXP (1), bit 6 = imprimante occupée (1), bit 7 = lecture cassette. | `port_b_composition` |
| CD-PPI-005 | Port C en sortie : bits 0-3 = ligne clavier, bit 4 = moteur cassette, bit 5 = écriture cassette, bits 7-6 = fonction du PSG (00 inactif, 01 lecture, 10 écriture, 11 sélection de registre). | `psg_function_lines` |
| CD-PPI-006 | Port A : en sortie, il porte la donnée vers le PSG ; en entrée, il lit la donnée du PSG (lecture de registre). | `psg_function_lines` |

## PSG AY-3-8912

| ID | Élément | Test |
|---|---|---|
| CD-PSG-001 | 16 registres avec masques : 0xFF, 0x0F, 0xFF, 0x0F, 0xFF, 0x0F, 0x1F, 0xFF, 0x1F, 0x1F, 0x1F, 0xFF, 0xFF, 0x0F, 0xFF, 0xFF. | `register_masks` |
| CD-PSG-002 | Le registre 14 (port A, en entrée) renvoie l'état de la ligne clavier choisie, actif à 0 (0xFF quand aucune touche n'est enfoncée). | `keyboard_read_via_port_a` |
| CD-PSG-003 | Horloge à 1 MHz et pas interne à 125 kHz (horloge / 8). Chaque voie de son a un compteur qui inverse sa sortie quand il atteint sa période (une période de 0 compte comme 1). | `tone_period` |
| CD-PSG-004 | Bruit : registre à décalage LFSR de 17 bits (taps 0 et 3), avancé à 62,5 kHz avec la période R6. | `noise_lfsr_runs` |
| CD-PSG-005 | Enveloppe : un pas tous les 2 × EP tics de 125 kHz, 16 pas, avec les formes CONT, ATT, ALT et HOLD (registre R13). Toute écriture dans R13 relance l'enveloppe. | `envelope_shapes` |
| CD-PSG-006 | Mixage : une voie sonne si (son ou son coupé) et (bruit ou bruit coupé), avec les bits d'activation dans R7. Volume logarithmique sur 16 niveaux ; le bit 4 de R8-R10 sélectionne le volume de l'enveloppe. | `mixer_and_volume` |
| CD-PSG-007 | Sortie stéréo ABC (A à gauche, B au centre, C à droite), rééchantillonnée à la fréquence de l'hôte par moyenne des tics (filtre « box »). | `sample_output_rate` |
| CD-PSG-009 | Entrée de diaphonie : un niveau 0/1 fourni à chaque µs passe par un filtre passe-haut du premier ordre (≈ 20 Hz, liaison C311 avant le volume) : une entrée constante ne produit aucun son. Il est ajouté à gain fixe (0,12 d'une voie à plein volume) aux deux côtés de la sortie. | `crosstalk_input` |
| CD-PSG-008 | Le clavier est une matrice `[u8; 10]` active à 0 : la ligne 9 contient le joystick 0 et Suppr, la ligne 6 le joystick 1. | `keyboard_read_via_port_a` |
