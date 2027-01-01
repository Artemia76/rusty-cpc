# Rusty CPC : émulateur Amstrad CPC pour PC et Raspberry Pi

**Français** · [English](README.en.md) · [Español](README.es.md)

<p align="center"><img src="assets/logo/rusty-cpc-logo.png" alt="Logo de Rusty CPC" width="320"></p>

Une émulation exacte des Amstrad CPC464, CPC664, CPC6128, 464+ et 6128+, en application pour
Windows, macOS et Linux, et en image SD pour Raspberry Pi 4 et 5 qui démarre directement sur le CPC,
comme à l'époque. La suite est décrite dans la [feuille de route](docs/feuille-de-route.md).

## Installation

Les paquets de chaque version sont sur la page
[Releases](https://github.com/Artemia76/rusty-cpc/releases) :

| Système | Paquet |
|---|---|
| Windows 10/11 (64 bits) | `Rusty-CPC-<version>-setup.exe` (installation), ou `…-windows-portable.zip` (version portable) |
| macOS 11 et suivants (Intel et Apple Silicon) | `Rusty-CPC-<version>-macos.dmg` : glisser Rusty CPC dans Applications |
| Debian, Ubuntu, Raspberry Pi OS | `rusty-cpc_<version>-1_amd64.deb` ou `_arm64.deb` : `sudo apt install ./rusty-cpc_….deb` |
| Autres Linux | `rusty-cpc-<version>-x86_64.AppImage` ou `-aarch64.AppImage` : rendre exécutable et lancer |
| Arch Linux | PKGBUILD du dépôt (voir ci-dessous), ou l'AppImage |
| Raspberry Pi 4 et 5 (carte SD) | `rusty-cpc-<version>-pi.img.xz` : voir ci-dessous |

**Raspberry Pi** : écrire l'image sur une carte SD avec Raspberry Pi Imager (choix d'une image
personnalisée). Remettre la carte dans le PC : la partition `RUSTYCPC` s'ouvre sur tout système ;
y déposer, si on le souhaite, disquettes et cassettes (marche à suivre dans `LISEZMOI.txt`). Le Pi démarre directement sur le CPC ; F12
ouvre le même menu que sur PC, avec « Éteindre ».

**Arch Linux** : les paquets AUR `rusty-cpc` et `rusty-cpc-bin` ne sont pas encore publiés (création
de compte AUR suspendue). En attendant, leurs PKGBUILD s'installent depuis le dépôt, par pacman :

```sh
git clone https://github.com/Artemia76/rusty-cpc
cd rusty-cpc/packaging/aur/rusty-cpc-bin   # binaire de la version publiée
# ou : cd rusty-cpc/packaging/aur/rusty-cpc   # compilé depuis les sources
makepkg -si
```

Les paquets ne sont pas encore signés :
- **Windows** : SmartScreen affiche « Windows a protégé votre ordinateur » : « Informations
  complémentaires », puis « Exécuter quand même ».
- **macOS** : au premier lancement, Gatekeeper refuse d'ouvrir l'application : Réglages Système →
  Confidentialité et sécurité → « Ouvrir quand même » (ou, dans un terminal :
  `xattr -dr com.apple.quarantine "/Applications/Rusty CPC.app"`).

### Où sont les fichiers

Les ROMs système du CPC sont incluses, avec l'autorisation d'Amstrad : 464, 664 et 6128 en anglais,
6128 en français et en espagnol, cartouche système des 464+ et 6128+ en anglais et en français. La
langue suit le clavier du système (français pour un clavier français, anglais sinon) et se change
dans le menu Machine (F12). Au premier lancement, Rusty CPC crée ses dossiers ; une ROM déposée dans
`roms/` sous le nom attendu remplace celle incluse (liste dans `roms/LISEZMOI.txt`, en anglais `README.txt`, en espagnol `LEEME.txt`).

Les menus de l'émulateur sont en français, en anglais ou en espagnol : par défaut dans la langue
du système, à changer dans Système → Langue des menus (F12).

| | Linux | Windows | macOS |
|---|---|---|---|
| Configuration (`config.ini`) | `~/.config/rusty-cpc` | `%APPDATA%\Rusty CPC` | `~/Library/Application Support/Rusty CPC` |
| ROMs, disquettes, cassettes, cartouches, snapshots, captures | `~/Documents/Rusty CPC` | `Documents\Rusty CPC` | `~/Documents/Rusty CPC` |

Vos ROMs vont dans le sous-dossier `roms/`. Une installation 0.1.0 qui avait déjà des ROMs dans
l'ancien dossier (`~/.local/share/rusty-cpc/roms`, `%APPDATA%\Rusty CPC\roms` ou
`~/Library/Application Support/Rusty CPC/roms`) continue de s'en servir.

Pour trouver ce dossier : F12 → Médias → Dossier des médias → « Ouvrir le dossier » l'ouvre dans le
gestionnaire de fichiers, et son chemin est écrit dessous. Le navigateur de fichiers du menu
(Insérer...) mène aussi au dossier personnel et aux Téléchargements : un jeu téléchargé s'insère
sans avoir à le déplacer.

Version portable : un dossier `media/` à côté de l'exécutable contient tout. `--media DIR` (ou la
variable `RUSTY_CPC_MEDIA`) impose un dossier unique, organisé comme le dossier `rusty-cpc/` de la
carte SD du Pi.

### Utilisation

- Ouvrir un jeu : double-clic sur un `.dsk`, `.cdt`, `.tzx`, `.sna`, `.cpr` ou `.zip`, glisser le
  fichier sur la fenêtre, ou `rusty-cpc jeu.dsk`.
- **F12** ouvre le menu (médias, machine, clavier, vidéo, son, système), **F1** l'aide des raccourcis,
  **F10** le menu Médias, **Maj+F10** retourne la disquette.
- Dans un dossier chargé, **Page préc.** et **Page suiv.** avancent d'un écran ; maintenir ces touches, les
  flèches ou la croix de la manette fait défiler la liste.
- Le menu Médias crée des disquettes (DATA ou SYSTEM) et des cassettes vierges ; la platine enregistre
  (`SAVE` sur cassette, choix « enregistrement »), et la cassette est réécrite en `.cdt` à l'éjection.
- La cassette de démonstration d'origine des 464, « Welcome to Amsoft » (1984, incluse avec
  l'autorisation d'Amstrad), est déposée dans `tapes/` : sur un 464, `RUN"`, puis F4 (PLAY).
- Options de ligne de commande : `rusty-cpc --help`.
- Débogage : `rusty-cpc 6128 --gdb 6128` ouvre un serveur au protocole GDB sur 127.0.0.1, pour lire et modifier les
  registres et la mémoire, poser des points d'arrêt et avancer pas à pas depuis un autre programme.
  Il s'ouvre aussi en cours de route : F12 → Système → Débogage
  ([détails](docs/cycle-en-v/04-conception/debogage.md)).

## Couches

| Couche | Emplacement | Rôle |
|---|---|---|
| Hyperviseur | `crates/hypervisor/` | Menu de pause F12, configuration machine, clavier, vidéo, navigateur de médias, création de disquettes et cassettes |
| Émulateur | `crates/cpc-core/`, `crates/cpc-formats/` | Z80, Gate Array, CRTC, PPI, PSG, FDC, ASIC Plus ; formats DSK/EDSK, CDT/TZX (lecture et enregistrement), SNA, CPR, ZIP |
| Contrat | `crates/platform-api/` | Traits qui découplent les couches |
| Frontal PC | `hosts/desktop/` | Application PC (SDL2) |
| Frontal Pi | `hosts/pi/` | Pi sous Linux sans bureau (DRM/KMS, ALSA, evdev) |
| Commun aux frontaux | `crates/host-common/` | Fichiers de la carte SD, ouverture des médias, écran d'accueil, cadence |
| Système du Pi | `pi/` | Image SD (Buildroot) : noyau Linux minimal, `rusty-init`, partitions |

## Construction

```sh
cargo test                 # émulateur et hyperviseur, sur PC (SDL2 du système sous Linux et macOS ; compilé sous Windows)
cargo run --release -p rusty-cpc
```

Lancé depuis le dépôt, Rusty CPC utilise le dossier `media/` du dépôt. Les paquets sont produits par
GitHub Actions à chaque tag `v*` : voir [packaging/README.md](packaging/README.md).

## Méthode

Le projet suit un **cycle en V**, documenté dans [docs/cycle-en-v/](docs/cycle-en-v/README.md) :
exigences, spécification, architecture et conception détaillée, chacune vérifiée par son niveau
de test (recette, système, intégration, unitaire), avec une matrice de traçabilité.
Les tests unitaires sont relancés automatiquement après chaque modification de source
(hook `.claude/hooks/run-unit-tests.sh`).

## ROMs

Les ROMs système sont dans [assets/roms/](assets/roms/LISEZMOI.md) (empreintes vérifiées contre MAME,
mention des droits d'Amstrad) et incluses dans l'exécutable ; les tests système s'en servent. Aucun
autre média n'est fourni. En développement, placez vos ROMs, cartouches, cassettes et disquettes
dans `media/`, qui est l'image du dossier `rusty-cpc/` de la carte SD. Voir
[media/README.md](media/README.md).

## Licence

GPL-3.0 ou ultérieure : voir [LICENSE](LICENSE). Les ROMs système des Amstrad CPC restent la
propriété d'Amstrad (BASIC et AMSDOS : Locomotive Software) et sont incluses avec son autorisation ;
les ROMs d'extension ne sont pas distribuées.
