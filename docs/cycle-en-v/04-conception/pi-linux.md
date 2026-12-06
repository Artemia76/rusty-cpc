# CD-HCO, CD-PI, CD-PIS — Pi sous Linux minimal

Architecture : AR-HCO, AR-PI, AR-PIS. Exigences : EX-PLT-001 à 008, EX-NET-004/005, EX-CTR-001.
Spécification : SP-PI-001 à 010.

Le Pi fait tourner l'émulateur comme seul programme, sur un Linux minimal construit avec Buildroot :
- le noyau lance `rusty-init` (PID 1), qui monte la partition des médias et lance aussitôt `rusty-cpc-pi` ;
- `rusty-cpc-pi` affiche l'image par DRM/KMS, sort le son par ALSA et lit les claviers et manettes par evdev, sans SDL ni serveur graphique.

Le même binaire tourne sur un PC sous Linux, depuis une console texte, ce qui permet de l'essayer sans Pi.

## Code commun aux frontaux (`crates/host-common`, CD-HCO)

| ID | Élément | Vérification |
|---|---|---|
| CD-HCO-001 | La crate `host-common` (std) reprend de `hosts/desktop` le système de fichiers `sd:` (`SdFs`, `HostFs`, `file_url` : CD-DSK-014), la structure `Layout` et le premier lancement (`first_run`, `LISEZMOI.txt` : CD-DSK-015), l'ouverture d'un média par son extension (`media_kind`, `commands` : CD-DSK-017) et l'écran d'accueil (`art` : CD-DSK-019). La détection des dossiers propres à chaque OS (`paths::detect`, CD-DSK-013) reste dans `hosts/desktop`. Les tests suivent leur code. | `desktop_fs`, `sd_routing`, `first_run`, `media_kind`, `art::*` |
| CD-HCO-002 | Écriture sûre (`write_file`) : les données sont écrites dans `<nom>.tmp` du même dossier, vidées sur le support (`File::sync_all`), puis le fichier est renommé à la place de l'ancien ; le dossier est ensuite vidé à son tour (Unix). Une coupure laisse l'ancienne ou la nouvelle version (SP-PI-007). Le PC en profite aussi. | `atomic_write` |
| CD-HCO-003 | Cadence (`Pacer`) : la règle de CD-DSK-004 sortie du frontal PC, en fonction pure de l'heure. `Pacer::next(now, audio_low) -> Wait` donne l'attente avant la trame suivante (une trame toutes les 19,968 ms ; si le son manque, trame suivante sans attendre, 5 au plus d'affilée ; plus de 100 ms de retard : échéance recalée). | `pacer::*` |
| CD-HCO-004 | `Layout::single(root)` : racine unique (`config = data = docs = root`), utilisée par `--media`, la version portable et le Pi. | `paths::*` |

## Frontal Pi (`hosts/pi`, binaire `rusty-cpc-pi`, CD-PI)

Le frontal ne se compile que sous Linux ; sur les autres systèmes, la crate est vide.

| ID | Élément | Vérification |
|---|---|---|
| CD-PI-001 | Ligne de commande : `rusty-cpc-pi [--media DIR] [--frames N] [--dump F.ppm]`. Le dossier par défaut est `/media/rusty-cpc`, le point de montage de `RUSTYCPC`. Les médias et le modèle viennent de `config.ini`, comme au démarrage normal du PC. `--frames` et `--dump` servent aux essais : sans écran disponible (session graphique ouverte sur le PC), l'image reste en mémoire. Le son passe par le périphérique ALSA `default` ; s'il ne s'ouvre pas, la sortie est muette et la session tourne normalement. | Essai `--frames` |
| CD-PI-002 | Carte vidéo : le premier `/dev/dri/cardN` qui accepte la prise de contrôle (DRM master) et a un connecteur branché. C'est `vc4` sur le Pi 4 et le Pi 5 (le Pi 5 a aussi une carte `v3d` sans connecteur, écartée), et la carte du PC en console texte. | Recette |
| CD-PI-003 | Choix du mode (`pick_mode`, fonction pure sur la liste des modes du connecteur) : 1280 × 720 à 50 Hz, sinon 1920 × 1080 à 50 Hz, sinon 720 × 576 à 50 Hz (modes entrelacés exclus) ; sinon le mode préféré de l'écran, et la cadence suit alors l'horloge (CD-PI-007) ; le bandeau l'annonce au démarrage. | `pick_mode` |
| CD-PI-004 | Affichage : deux tampons « dumb » XRGB8888 à la taille du mode, présentés à tour de rôle par page flip. `present()` attend la fin du flip précédent (événement DRM) avant de dessiner dans l'autre tampon : en mode 50 Hz, c'est le balayage de l'écran qui cadence l'émulation. La surface de l'hyperviseur reste 768 × 560 (CD-API-002). | Recette REC-PLT-004 |
| CD-PI-005 | Mise à l'échelle (`fit(w, h)`, fonction pure) : hauteur `280 · k` avec `k = ⌊h / 280⌋` (lignes nettes : 2 en 720p et 576p, 3 en 1080p) ; largeur `min(w, hauteur · 768 / 560)`, le rapport de l'image du PC ; image centrée, bandes noires. La copie se fait au plus proche voisin, avec une table des colonnes source calculée une fois. Les bandes noires ne sont dessinées qu'une fois par tampon. | `fit`, `blit` |
| CD-PI-006 | Son : ALSA, périphérique `default` (réglé par `/etc/asound.conf` : HDMI, ou jack du Pi 4 si `[audio] output=jack`) ; 48 kHz, i16 stéréo entrelacé, tampon de 4096 trames, écriture non bloquante. `queued()` est le délai de la carte (`snd_pcm_delay`). Après un sous-régime (`EPIPE`), la sortie est relancée (`prepare`). La réserve et la compensation de dérive sont celles de la session (CD-SES-009). Elles absorbent aussi l'écart entre la trame du CPC (50,08 Hz) et l'HDMI (50,00 Hz). | Recette REC-PLT-005 |
| CD-PI-007 | Boucle (`run_loop`, générique sur `Platform`) : `Session::frame` jusqu'à « Eteindre » ou « Redemarrer » ; la session présente elle-même chaque trame (`Video::present`). En mode 50 Hz, cette présentation attend le balayage et suffit à la cadence ; sinon `Pacer` règle l'attente (CD-HCO-003). Pour les essais, `--frames` fait tourner la boucle sans attente. | INT-021 |
| CD-PI-008 | Entrées : chaque `/dev/input/eventN` qui a la touche `KEY_A` (clavier) ou `BTN_GAMEPAD` / `BTN_JOYSTICK` (manette) est ouvert en non bloquant et pris en exclusivité (`EVIOCGRAB`), pour que la console ne reçoive pas les frappes. Le dossier est relu toutes les 50 trames (branchement à chaud, sans udev). Une erreur de lecture (`ENODEV`) referme le périphérique. Les répétitions (valeur 2) sont ignorées. | Recette REC-PLT-006 |
| CD-PI-009 | Codes des touches (`evdev_to_hid`, table) : code Linux `KEY_*` → usage HID page 7, l'inverse de la table `hid_keyboard` du noyau. Les codes inconnus sont ignorés. Verr Num : `num_lock()` renvoie `None` (l'hyperviseur le suit lui-même, CD-API-004) ; le voyant du clavier n'est pas piloté en phase 7. `host_layout()` renvoie `None` : l'agencement se règle dans le menu Clavier, `auto` donnant QWERTY US. | `evdev_to_hid` |
| CD-PI-010 | Manettes (`pad_state`) : `ABS_X`/`ABS_Y` (au-delà du quart de la course depuis le centre) et `ABS_HAT0X`/`ABS_HAT0Y` donnent haut, bas, gauche et droite ; `BTN_SOUTH` est le bouton 1 et `BTN_EAST` le bouton 2. La première manette est la 0, la suivante la 1. | `pad_state` |
| CD-PI-011 | Fin : `Action::Quit` (« Eteindre ») termine avec le code 0, et `Action::Reboot` (« Redemarrer ») avec le code 10, après `Session::shutdown` (médias modifiés réécrits). Une erreur au démarrage (`Session::new`) est dessinée à l'écran avec le contenu de `roms/LISEZMOI.txt`, jusqu'à une touche, puis termine avec le code 0. Sans ROM, il n'y a pas de police du CPC : l'écran d'erreur prend la police 8 × 8 libre de la crate `font8x8` (MIT), placée en &3800 d'une ROM factice. | `exit_code`, `error_screen` |
| CD-API-006 | `Platform::power_menu()` (faux par défaut) : vrai sur Pi. La page Systeme du menu propose alors « Eteindre » (`Command::Quit`) et « Redemarrer » (`Command::Reboot`, qui renvoie `Action::Reboot`) au lieu de « Quitter ». | `menu::*` |

## Système du Pi (`pi/`, arbre externe Buildroot, CD-PIS)

| ID | Élément | Vérification |
|---|---|---|
| CD-PIS-001 | Arborescence : `pi/external.desc`, `Config.in`, `external.mk` ; `configs/rusty_cpc_pi_defconfig` ; `board/rusty-cpc/` (`config.txt`, `cmdline.txt`, `genimage.cfg`, `linux.fragment`, `post-build.sh`, `post-image.sh`, `overlay/`) ; `package/rusty-cpc/` ; `build.sh`, qui télécharge la version de Buildroot fixée (branche LTS `2026.02.x`) et construit l'image hors du dépôt. | `build.sh` |
| CD-PIS-002 | Chaîne de compilation externe Bootlin aarch64 glibc (stable). Noyau : dépôt `raspberrypi/linux` à un commit fixé, `bcm2711_defconfig` réduit par `linux.fragment`. Le même `kernel8.img` démarre le Pi 4 et le Pi 5 : `config.txt` impose `kernel=kernel8.img` dans `[pi5]` à la place du `kernel_2712.img` habituel. | REC-PLT-001 |
| CD-PIS-003 | `linux.fragment` : intégrés au noyau, les pilotes utiles avant le lancement de l'émulateur : SD (`sdhci-iproc`, `sdhci-brcmstb`), squashfs, vfat avec les pages de codes 437 et ISO 8859-1, DRM `vc4` avec son HDMI, `snd-bcm2835` (jack du Pi 4), USB (xhci et dwc2) et HID, evdev, gpiochip, et sur le Pi 5 le RP1 (PCIe, pinctrl, xhci, réseau `macb`). Ethernet `GENET` du Pi 4. En modules, chargés en arrière-plan : Wi-Fi `brcmfmac`, dont le micrologiciel est sur le système, et `cifs`/`nfs`. Retirés : console sur l'écran (`FRAMEBUFFER_CONSOLE`), logo, débogage, les sous-systèmes inutiles (son des autres cartes, caméra, Bluetooth). | `post-build.sh` vérifie la configuration |
| CD-PIS-004 | `config.txt` : `arm_64bit=1`, `boot_delay=0`, `disable_splash=1`, `avoid_warnings=1`, `disable_overscan=1`, `dtoverlay=vc4-kms-v3d`, `dtparam=audio=on`, `force_eeprom_read=0`, `[pi5] kernel=kernel8.img`. `cmdline.txt` : `root=/dev/mmcblk0p2 rootfstype=squashfs ro rootwait init=/sbin/rusty-init console=tty3 quiet loglevel=0 vt.global_cursor_default=0`. | REC-PLT-003 |
| CD-PIS-005 | Image (`genimage.cfg`) : table MBR ; `boot` FAT32 64 Mio (label `BOOT`) ; système squashfs (compression lz4, rapide à lire) ; `RUSTYCPC` FAT32 64 Mio (label `RUSTYCPC`), qui contient déjà les dossiers vides, `LISEZMOI.txt`, `wifi-exemple.txt` et le témoin `.agrandir`. L'image est compressée en `.img.xz`. | `fdisk -l`, `unsquashfs -l` |
| CD-PIS-006 | `rusty-init` (script BusyBox `ash`, PID 1) : <br>(1) monte `/proc`, `/sys`, `/dev` (devtmpfs), `/tmp` et `/run` (tmpfs) ; <br>(2) monte `/dev/mmcblk0p3` sur `/media/rusty-cpc` (`vfat`, `noatime`, `flush` désactivé, `errors=remount-ro`) ; une partition sale est d'abord vérifiée par `fsck.fat -a` (rapide sur FAT) ; <br>(3) si `.agrandir` existe, agrandissement (CD-PIS-007) ; <br>(4) lance `rusty-cpc-pi` au premier plan ; <br>(5) en arrière-plan, et seulement après le lancement : `modprobe brcmfmac`, puis `wpa_supplicant` si `wifi.txt` existe, et `udhcpc` sur `eth0` et `wlan0` ; <br>(6) à la fin de l'émulateur : code 0 → `sync`, démontage, extinction (`poweroff -f`) ; code 10 → idem puis redémarrage ; autre code (plantage) → relance une fois, puis extinction avec un message sur `tty1`. | Recette REC-PLT-003, REC-PLT-008 |
| CD-PIS-007 | Agrandissement au premier démarrage : les fichiers de `RUSTYCPC` sont copiés en mémoire (`/tmp`, la partition fait 64 Mio). Ils comprennent les ROMs que l'utilisateur a pu déposer depuis un PC avant le premier démarrage. La partition 3 est ensuite étendue jusqu'à la fin de la carte (`sfdisk -N 3`) et reformatée (`mkfs.vfat -F 32 -n RUSTYCPC`), puis les fichiers sont recopiés et `.agrandir` est supprimé. | REC-PLT-002 |
| CD-PIS-008 | `wifi.txt` : deux lignes, `ssid=…` et `psk=…` (et `pays=FR` facultatif, code du pays pour la réglementation radio) ; `rusty-init` en tire `/run/wpa_supplicant.conf`. Le menu Réseau de la phase 10 écrira ce même fichier. | REC-NET-004 |
| CD-PIS-009 | Paquet `rusty-cpc` (infrastructure `cargo-package`) : sources du dépôt local (`RUSTY_CPC_SITE_METHOD = local`, `RUSTY_CPC_SITE = $(BR2_EXTERNAL_RUSTY_CPC_PATH)/..`), `cargo build --profile dist -p rusty-cpc-pi` ; installe `/usr/bin/rusty-cpc-pi`. Si le Rust de Buildroot est trop ancien pour le workspace, `build.sh` compile d'abord avec `cargo` (`--target aarch64-unknown-linux-gnu`, éditeur de liens et sysroot du SDK Buildroot) et le paquet installe le binaire obtenu. | `build.sh` |
| CD-PIS-010 | Journal de démarrage : si le fichier `RUSTYCPC/bootlog` existe, `rusty-init` y ajoute à chaque étape le temps depuis le démarrage du noyau (`/proc/uptime`), et `rusty-cpc-pi` y note la première trame présentée. Le temps du firmware, avant le noyau, se mesure en filmant l'écran. | Mesure REC-PLT-003 |
| CD-PIS-011 | `pi-image.yml` : déclenché par un tag `v*` et à la main ; Ubuntu x86_64 ; cache des téléchargements de Buildroot et de `ccache` ; `pi/build.sh` ; dépose `rusty-cpc-<version>-pi.img.xz` sur la version brouillon du tag (créée par `release.yml`, CD-PKG-002) et ajoute sa somme à `SHA256SUMS`. | Essai `workflow_dispatch` |

## Tests

| ID | Vérifie | Description |
|---|---|---|
| TU `atomic_write` | CD-HCO-002 | Écriture, remplacement, aucun `.tmp` laissé. |
| TU `pacer::*` | CD-HCO-003 | Cadence nominale, rattrapage limité à 5, recalage après 100 ms de retard. |
| TU `pick_mode` | CD-PI-003 | Préférences 50 Hz, modes entrelacés exclus, repli sur le mode préféré. |
| TU `fit`, `blit` | CD-PI-005 | Rectangles en 720p, 1080p, 576p et 1366 × 768 ; une colonne et une ligne copiées au bon endroit. |
| TU `evdev_to_hid` | CD-PI-009 | Lettres, chiffres, F1 à F12, pavé numérique, modificateurs ; code inconnu ignoré. |
| TU `pad_state` | CD-PI-010 | Axes, croix (hat) et boutons. |
| TU `exit_code`, `error_screen`, `menu::power_menu` | CD-PI-011, CD-API-006 | Codes de sortie ; écran d'erreur avec la police de repli ; entrées Eteindre et Redemarrer sur Pi seulement. |
| INT-021 | AR-HCO + AR-PI | `run_loop` avec une plate-forme factice (`power_menu` vrai, ROM factice) : chaque trame est présentée ; en mode horloge, 10 trames durent au moins 9 × 19,968 ms ; « Redemarrer » puis « Eteindre », choisis dans le menu, rendent `Action::Reboot` et `Action::Quit`. Le démarrage réel jusqu'à `Ready` est vérifié par `rusty-cpc-pi --frames 120 --dump` avec les ROMs du dossier `media/`. |
