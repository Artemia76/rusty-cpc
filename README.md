# Rusty CPC : Amstrad CPC sur Raspberry Pi 4

<p align="center"><img src="assets/logo/rusty-cpc-logo.png" alt="Logo de Rusty CPC" width="320"></p>

Un OS bare-metal pour Raspberry Pi 4 (AArch64) qui démarre directement sur une émulation
exacte des Amstrad CPC464, CPC664, CPC6128, 464+ et 6128+.

## Couches

| Couche | Emplacement | Rôle |
|---|---|---|
| OS | `kernel/` | Boot en assembleur, pilotes (HDMI, SD, USB, Ethernet, audio), multicœur |
| Hyperviseur | `crates/hypervisor/` | Menus de pause, configuration machine, clavier, vidéo, sources de fichiers réseau et SD |
| Émulateur | `crates/cpc-core/`, `crates/cpc-formats/` | Z80, Gate Array, CRTC, PPI, PSG, FDC, ASIC Plus ; formats DSK, CDT, SNA, CPR |
| Contrat | `crates/platform-api/` | Traits qui découplent les couches |
| Frontal PC | `hosts/desktop/` | Exécution sur PC (SDL2) pour le développement et les tests |

## Construction

```sh
cargo test                 # émulateur et hyperviseur, sur PC
cargo run --release -p rusty-cpc
cd kernel && cargo build --release   # noyau Pi 4 (cible aarch64-unknown-none)
```

## Méthode

Le projet suit un **cycle en V**, documenté dans [docs/cycle-en-v/](docs/cycle-en-v/README.md) :
exigences, spécification, architecture et conception détaillée, chacune vérifiée par son niveau
de test (recette, système, intégration, unitaire), avec une matrice de traçabilité.
Les tests unitaires sont relancés automatiquement après chaque modification de source
(hook `.claude/hooks/run-unit-tests.sh`).

## ROMs

Aucun média n'est fourni dans le dépôt. Placez vos ROMs, cartouches, cassettes et
disquettes dans `media/` (sur PC), qui est l'image du dossier `rusty-cpc/` de la carte SD.
Voir [media/README.md](media/README.md).

## Licence

GPL-3.0 ou ultérieure : voir [LICENSE](LICENSE). Les ROMs des Amstrad CPC et des extensions
restent la propriété de leurs ayants droit et ne sont pas distribuées ici.
