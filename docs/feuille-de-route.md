# Feuille de route de Rusty CPC

Version 3 (décembre 2026). Elle remplace la version 2, qui visait un noyau bare-metal pour le Pi 4 seul.
Le Pi tourne désormais sous un Linux minimal construit avec Buildroot, sur Pi 4 et Pi 5 : le firmware du Pi
prend de toute façon 1 à 2 s avant le noyau, le Pi 5 passe par la puce RP1 (PCIe) pour le GPIO, l'USB et
le réseau, et Linux apporte les pilotes Wi-Fi, TCP/IP, SMB et NFS.

## Cibles

Un seul code d'émulation (`cpc-core`, `cpc-formats`) et un seul hyperviseur (`hypervisor`), tous en
`no_std` et branchés sur `platform-api`. Deux façons de le faire tourner :

| Cible | Couche basse | Rôle |
|---|---|---|
| **Application PC** (Linux, Windows, macOS) | `hosts/desktop` : SDL2 + système d'exploitation | Version simple à installer ; banc d'essai de l'hyperviseur |
| **Pi** (Raspberry Pi 4 et 5) | `hosts/pi` : DRM/KMS, ALSA, evdev, GPIO, sur un Linux minimal (`pi/`, Buildroot) qui lance l'émulateur comme seul programme | Le CPC d'origine : on allume, et le BASIC (ou le menu de la cartouche des Plus) apparaît en 2 à 3 s ; boîtier, clavier mécanique, médias sur la carte SD |

Le code commun aux deux frontaux (système de fichiers, ouverture des médias, écran d'accueil, boucle
de session) est dans `crates/host-common`.

## Phases

| Phase | Contenu | État |
|---|---|---|
| 0 | Socle : dépôt, workspace, cycle en V, tests automatiques | ✅ `phase-0` |
| 1 | Z80 exact (zexdoc, zexall, z80test) | ✅ `phase-1` |
| 2 | CPC 464, 664, 6128 sur PC | ✅ `phase-2` |
| 3 | Médias : DSK/EDSK + FDC, CDT/TZX + cassette, SNA | ✅ `phase-3` |
| 4 | 464+ et 6128+ : ASIC, cartouches CPR | ✅ `phase-4` |
| 5 | **Hyperviseur commun** (pause F12, menus, configuration, navigateur de médias, agencements clavier) ; le frontal PC passe par `platform-api` | ✅ `phase-5` |
| 6 | **Application PC** : paquets Windows (installateur), macOS (DMG), Linux (`.deb`, AppImage) et Arch (script de construction et d'installation locales ; publication AUR abandonnée pour le moment), produits par GitHub Actions ; emplacements des fichiers propres à chaque OS ; écran d'accueil ; documentation utilisateur. Versions v0.1.0 à v0.1.2 | ✅ `phase-6` |
| 7 | **Pi sous Linux minimal** : image Buildroot unique pour Pi 4 et Pi 5 (`pi/`), lancement de l'émulateur par `rusty-init` (PID 1), frontal `hosts/pi` (DRM/KMS, ALSA, evdev), partition `RUSTYCPC` ouverte depuis n'importe quel PC, HDMI 50 Hz, menu Éteindre, image `.img.xz` produite par la CI à chaque version, temps de démarrage mesuré (3 s au plus, objectif 2 s) | |
| 8 | **Exactitude du CRTC** : suite Shaker (types 0 à 4), démos à effets de raster | |
| 9 | **Boîtier** : matrice clavier CPC 10 × 8 balayée sur le GPIO, boutons (arrêt propre, reset), voyants (alimentation, disquette, cassette), port joystick DB9, plan de câblage d'une carte d'extension, disposition QMK conseillée pour un clavier USB mécanique | |
| 10 | **Réseau et fichiers** : page Réseau du menu F12 (Ethernet et Wi-Fi, DHCP ou adresse statique) sur le Pi ; page Carte SD (parcourir, renommer, supprimer, copier) ; interface web inspirée de celle de la carte M4 (envoi et récupération de fichiers, reset, médias, configuration). Fonctionne aussi sur PC, sauf la page Réseau. La carte M4 n'est pas émulée : le CPC ne voit que les médias montés | |
| 11 | **Image SD finale** : installation par Raspberry Pi Imager, mise à jour en remplaçant l'image sans toucher à la partition `RUSTYCPC` | |

Hors phases : débogage à distance par le protocole GDB (`--gdb PORT`, application PC), pour lire et modifier registres
et mémoire depuis un outil de développement ([conception](cycle-en-v/04-conception/debogage.md)).

Affichage plein écran du Pi (phase 7) : sortie HDMI à 50 Hz (576p50, 720p50 ou 1080p50) pour
suivre la trame du CPC sans saccade ; image 768 × 280 agrandie sur toute la hauteur de l'écran en
gardant le rapport 4:3 du moniteur CTM, bandes noires sur les côtés. Toujours en plein écran : le menu
n'a ni taille de fenêtre ni bascule F2 (CD-API-007).

Le réseau et le stockage viennent du système d'exploitation, sur PC comme sur Pi (fichiers locaux,
partages montés, HTTP). Sur Pi, le Wi-Fi et le DHCP sont lancés par `rusty-init` en arrière-plan.
