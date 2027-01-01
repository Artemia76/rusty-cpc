# 03 — Architecture

## Composants (AR-*)

| ID | Composant | Crate / module | Responsabilité | Interfaces |
|---|---|---|---|---|
| AR-API | Contrat de plate-forme | `platform-api` | Traits `Video`, `Audio`, `Input`, `Clock`, `FileSystem`, `Net`, `Platform` | Fourni par les frontaux PC et Pi |
| AR-Z80 | CPU Z80 | `cpc-core::z80` | Exécution des instructions, interruptions, wait states | Trait `Bus` |
| AR-GA | Gate Array | `cpc-core::gate_array` | Palette, mode écran, ROM on/off, interruptions, génération des pixels | Port `0x7Fxx` (A15=0, A14=1) |
| AR-CRTC | CRTC 6845 | `cpc-core::crtc` | Compteurs, adresses mémoire vidéo, HSYNC, VSYNC, DISPEN | Port `0xBCxx` à `0xBFxx` (A14=0) |
| AR-PPI | PPI 8255 | `cpc-core::ppi` | Bus PSG, choix de ligne clavier, VSYNC, cassette, liaisons LK | Port `0xF4xx` à `0xF7xx` (A11=0) |
| AR-PSG | AY-3-8912 | `cpc-core::psg` | Son 3 voies, port A = clavier | Via PPI |
| AR-MEM | Mémoire | `cpc-core::memory` | RAM 64 à 576 Ko, ROM basse et hautes, banking | Port `0xDFxx` (choix ROM), `0x7Fxx` (banking) |
| AR-FDC | µPD765 | `cpc-core::fdc` | Contrôleur disquette | Port `0xFB7E/0xFB7F`, moteur `0xFA7E` |
| AR-ASIC | ASIC Plus | `cpc-core::asic` | Sprites, PRI, DMA son, palette 12 bits | Page `0x4000` à `0x7FFF` déverrouillée |
| AR-MAC | Machine | `cpc-core::machine` | Assemble les composants, décode les E/S, exécute une trame | Implémente `z80::Bus` ; API `run_frame()` |
| AR-FMT | Formats | `cpc-formats` | DSK/EDSK, CDT/TZX, SNA, CPR | Parse `&[u8]` vers des structures |
| AR-HYP | Hyperviseur | `hypervisor` | Menus, configuration, VFS | Dépend de `platform-api` et `cpc-core` |
| AR-DSK | Frontal desktop | `hosts/desktop` | Implémentation SDL2 de `Platform` | Exécutable PC |
| AR-HCO | Commun aux frontaux | `crates/host-common` (std) | Système de fichiers `sd:` sur des dossiers de l'hôte, ouverture d'un média par son extension, écran d'accueil, cadence des trames | Utilisé par `hosts/desktop` et `hosts/pi` |
| AR-DBG | Débogage | `cpc-core::debug`, `hypervisor::gdb`, `host-common::gdb` | Points d'arrêt et accès à la machine ; protocole GDB ; serveur TCP | `--gdb PORT` (application PC) |
| AR-PI | Frontal Pi | `hosts/pi` | Implémentation de `Platform` sous Linux sans bureau : DRM/KMS, ALSA, evdev ; extinction et redémarrage | Exécutable `rusty-cpc-pi` |
| AR-PIS | Système du Pi | `pi/` (arbre externe Buildroot) | Image SD : noyau, `rusty-init`, partitions, réseau | `rusty-cpc-<version>-pi.img.xz` |

## Règles d'architecture

- **AR-R1** : `cpc-core`, `cpc-formats` et `hypervisor` sont `no_std` + `alloc`. Ils n'appellent jamais le système hôte directement (EX-CTR-003).
- **AR-R2** : chaque puce est un module autonome, testable seul. Seul `machine` connaît le câblage (décodage d'adresses, signaux entre puces).
- **AR-R3** : le temps est piloté par le CPU. La machine avance les autres puces de N µs après chaque instruction, et rattrape leur retard (« catch-up ») avant chaque accès E/S daté.
- **AR-R4** : les ROMs sont injectées par l'appelant, sous forme d'octets. `cpc-core` ne lit aucun fichier.
- **AR-R5** : un frontal ne contient que ce qui est propre à sa plate-forme ; tout ce qui sert aux deux frontaux va dans `host-common`.

## Tests d'intégration (INT-*)

| ID | Vérifie | Description |
|---|---|---|
| INT-001 | AR-MAC + AR-Z80 + AR-MEM | Une ROM de test minimale écrite à la main s'exécute, et le banking ROM/RAM est conforme. |
| INT-002 | AR-MAC + AR-GA + AR-CRTC | Avec une configuration CRTC standard, une trame dure 19 968 µs et produit 6 interruptions. |
| INT-003 | AR-MAC + AR-PPI + AR-PSG | Une touche pressée dans la matrice est lue par le CPU via PPI et PSG. |
| INT-004 | AR-MAC + AR-GA | Un OUT palette pendant l'affichage change la couleur à partir du milieu du bon caractère, sur CPC comme sur Plus (CD-GA-011). |
| INT-005, INT-006 | AR-MAC + cassette, AR-FDC | Voir [04-conception/fdc-cassette-sna.md](04-conception/fdc-cassette-sna.md). |
| INT-017, SYS-MF2-001 | AR-MAC + Multiface II + AR-HYP | Voir [04-conception/multiface.md](04-conception/multiface.md). |
| INT-007, INT-008 | AR-MAC + AR-ASIC + AR-MEM | Interruption raster et rendu Plus : voir [04-conception/plus-asic.md](04-conception/plus-asic.md). |
| INT-009, INT-010 | AR-HYP + AR-API + AR-MAC | Session, menus et configuration sur une plate-forme factice : voir [04-conception/hyperviseur.md](04-conception/hyperviseur.md). |
| INT-021 | AR-HCO + AR-PI | La boucle de session du Pi, avec une vidéo, un son et des entrées factices, présente chaque trame et suit la cadence de 50 Hz ; « Eteindre » et « Redemarrer » rendent la main avec l'action demandée. Voir [04-conception/pi-linux.md](04-conception/pi-linux.md). |
| INT-029 | AR-MAC + AR-GA | L'interruption du Gate Array arrive 2 µs avant la fin de la HSYNC (CD-GA-005). |
| INT-030 | AR-MAC + AR-GA | En mode 2, les pixels sortent un pixel plus tôt qu'en mode 0, sans déplacer le bord gauche de la zone affichée, sur CPC comme sur Plus (CD-GA-012). |
| INT-031 à INT-035 | AR-DBG | Débogage par le protocole GDB, sans puis avec le réseau : voir [04-conception/debogage.md](04-conception/debogage.md). |
| INT-036 | AR-HYP + AR-API | Défilement du navigateur de fichiers par maintien d'une touche ou de la croix : voir [04-conception/hyperviseur.md](04-conception/hyperviseur.md). |
