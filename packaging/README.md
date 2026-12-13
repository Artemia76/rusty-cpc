# Paquets de Rusty CPC

Conception : [docs/cycle-en-v/04-conception/distribution.md](../docs/cycle-en-v/04-conception/distribution.md) (CD-PKG).
Les paquets sont produits par GitHub Actions (`.github/workflows/release.yml`) à chaque tag `v*`.
Les ROMs système du CPC sont dans l'exécutable (avec l'autorisation d'Amstrad, voir `THIRD-PARTY.md`).

| Dossier | Paquets | Construction locale |
|---|---|---|
| `linux/` | `.deb` (cargo-deb, réglages dans `hosts/desktop/Cargo.toml`), AppImage, archive `.tar.gz` | `cargo deb -p rusty-cpc --profile dist` ; `cargo build -p rusty-cpc --profile dist && packaging/linux/package.sh target/dist/rusty-cpc 0.1.0 x86_64 sortie/` |
| `windows/` | Programme d'installation Inno Setup ; l'archive portable est faite par le workflow (notes de `media\` dans `windows/portable/`) | `cargo build -p rusty-cpc --profile dist --features static-sdl,gui` puis `ISCC /DAppVersion=0.1.0 /DBinDir=..\..\target\dist packaging\windows\rusty-cpc.iss` |
| `macos/` | `Rusty CPC.app` dans un `.dmg` | Sur macOS : `cargo build -p rusty-cpc --profile dist --features static-sdl && packaging/macos/package.sh target/dist/rusty-cpc 0.1.0 sortie/` |
| `aur/` | `rusty-cpc` (compilé chez l'utilisateur) et `rusty-cpc-bin` (archive Linux de la version) | `cd packaging/aur/rusty-cpc && makepkg -si` (après publication du tag) |

`THIRD-PARTY.md` (licences des composants tiers) est livré dans chaque paquet avec `LICENSE`.
