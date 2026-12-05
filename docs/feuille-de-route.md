# Feuille de route de Rusty CPC

Version 2 (décembre 2026). Elle remplace le plan initial, qui ne visait que le Raspberry Pi en bare-metal.

## Cibles

Un seul code d'émulation (`cpc-core`, `cpc-formats`) et un seul hyperviseur (`hypervisor`), tous en
`no_std` et branchés sur `platform-api`. Trois façons de le faire tourner :

| Cible | Couche basse | Rôle |
|---|---|---|
| **Application PC** (Linux, Windows, macOS) | `hosts/desktop` : SDL2 + système d'exploitation | Version simple à installer, utilisable tôt ; banc d'essai de l'hyperviseur |
| **Pi sous Linux** (étape intermédiaire) | La même application, compilée pour `aarch64-unknown-linux-gnu`, sur Raspberry Pi OS Lite sans bureau (SDL2 en KMS/DRM, ALSA) | Pi jouable tôt ; solution de repli si une partie bare-metal bloque |
| **Pi natif** (cible finale) | `kernel/` : noyau bare-metal Rust + asm AArch64 | Démarrage direct, sans Linux (EX-PLT-001) |

## Phases

| Phase | Contenu | État |
|---|---|---|
| 0 | Socle : dépôt, workspace, cycle en V, tests automatiques | ✅ `phase-0` |
| 1 | Z80 exact (zexdoc, zexall, z80test) | ✅ `phase-1` |
| 2 | CPC 464, 664, 6128 sur PC | ✅ `phase-2` |
| 3 | Médias : DSK/EDSK + FDC, CDT/TZX + cassette, SNA | ✅ `phase-3` |
| 4 | 464+ et 6128+ : ASIC, cartouches CPR | ✅ `phase-4` |
| 5 | **Hyperviseur commun** (pause F12, menus, configuration, navigateur de médias, agencements clavier) ; le frontal PC passe par `platform-api` | ✅ `phase-5` |
| 6 | **Application PC** : paquets Windows (installateur), macOS (DMG), Linux (`.deb`, AppImage) et Arch (PKGBUILD ; publication AUR en attente d'un compte), produits par GitHub Actions ; emplacements des fichiers propres à chaque OS ; écran d'accueil ; documentation utilisateur. Versions v0.1.0 à v0.1.2 | ✅ `phase-6` |
| 7 | **Pi sous Linux** : compilation croisée aarch64, Raspberry Pi OS Lite, démarrage direct sur l'émulateur, image SD préparée | |
| 8 | **Exactitude du CRTC** : suite Shaker (types 0 à 4), démos à effets de raster | |
| 9 | Noyau Pi natif : démarrage, UART, framebuffer, timer (QEMU puis Pi réel) | |
| 10 | Pilotes Pi natifs : carte SD/FAT, son, USB HID | |
| 11 | Réseau natif : Ethernet GENET, HTTP/TFTP, SMB2/NFS | |
| 12 | Wi-Fi natif | |
| 13 | Image SD native installable | |

Affichage plein écran du Pi (phases 7 et 9) : sortie HDMI à 50 Hz (576p50, 720p50 ou 1080p50) pour
suivre la trame du CPC sans saccade ; image 768 × 280 agrandie en gardant le rapport 4:3 du moniteur
CTM, avec un facteur vertical entier (lignes nettes) et un facteur horizontal qui garde lisibles les
pixels fins du mode 2 (640 points) ; bandes noires autour. Réglage partagé avec le PC (`[video]
fullscreen`, CD-API-005).

Sur PC et sur Pi sous Linux, le réseau et le stockage viennent du système d'exploitation (fichiers locaux,
partages montés, HTTP). Les phases 11 et 12 ne concernent que le Pi natif.
