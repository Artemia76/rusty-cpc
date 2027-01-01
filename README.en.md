# Rusty CPC: Amstrad CPC emulator for PC and Raspberry Pi

[Français](README.md) · **English** · [Español](README.es.md)

<p align="center"><img src="assets/logo/rusty-cpc-logo.png" alt="Rusty CPC logo" width="320"></p>

An accurate emulation of the Amstrad CPC464, CPC664, CPC6128, 464+ and 6128+, as an application for
Windows, macOS and Linux, and as an SD image for Raspberry Pi 4 and 5 that boots straight into the
CPC, just like back then. What comes next is described in the [roadmap](docs/feuille-de-route.md)
(in French).

## Installation

The packages of each version are on the
[Releases](https://github.com/Artemia76/rusty-cpc/releases) page:

| System | Package |
|---|---|
| Windows 10/11 (64-bit) | `Rusty-CPC-<version>-setup.exe` (installer), or `…-windows-portable.zip` (portable version) |
| macOS 11 and later (Intel and Apple Silicon) | `Rusty-CPC-<version>-macos.dmg`: drag Rusty CPC into Applications |
| Debian, Ubuntu, Raspberry Pi OS | `rusty-cpc_<version>-1_amd64.deb` or `_arm64.deb`: `sudo apt install ./rusty-cpc_….deb` |
| Other Linux | `rusty-cpc-<version>-x86_64.AppImage` or `-aarch64.AppImage`: make it executable and run it |
| Arch Linux | PKGBUILD from the repository (see below), or the AppImage |
| Raspberry Pi 4 and 5 (SD card) | `rusty-cpc-<version>-pi.img.xz`: see below |

**Raspberry Pi**: write the image to an SD card with Raspberry Pi Imager (choose a custom image).
Put the card back into the PC: the `RUSTYCPC` partition opens on any system; copy disks and tapes
onto it if you wish (instructions in `README.txt`). The Pi boots straight into the CPC; F12 opens
the same menu as on PC, with "Shut down".

**Arch Linux**: the AUR packages `rusty-cpc` and `rusty-cpc-bin` are not published yet (AUR account
creation suspended). Meanwhile, their PKGBUILDs install from the repository, through pacman:

```sh
git clone https://github.com/Artemia76/rusty-cpc
cd rusty-cpc/packaging/aur/rusty-cpc-bin   # binary of the released version
# or: cd rusty-cpc/packaging/aur/rusty-cpc   # built from the sources
makepkg -si
```

The packages are not signed yet:
- **Windows**: SmartScreen shows "Windows protected your PC": "More info", then "Run anyway".
- **macOS**: on the first start, Gatekeeper refuses to open the application: System Settings →
  Privacy & Security → "Open Anyway" (or, in a terminal:
  `xattr -dr com.apple.quarantine "/Applications/Rusty CPC.app"`).

### Where the files are

The CPC system ROMs are included, with the permission of Amstrad: 464, 664 and 6128 in English,
6128 in French and Spanish, 464+ and 6128+ system cartridge in English and French. The language
follows the system keyboard (French for a French keyboard, English otherwise) and can be changed in
the Machine menu (F12). On the first start, Rusty CPC creates its folders; a ROM placed in `roms/`
under the expected name replaces the included one (list in `roms/README.txt`, in French
`LISEZMOI.txt`, in Spanish `LEEME.txt`).

The emulator menus are in English, French or Spanish: by default in the system language, to be
changed in System → Menu language (F12).

| | Linux | Windows | macOS |
|---|---|---|---|
| Settings (`config.ini`) | `~/.config/rusty-cpc` | `%APPDATA%\Rusty CPC` | `~/Library/Application Support/Rusty CPC` |
| ROMs, disks, tapes, cartridges, snapshots, screenshots | `~/Documents/Rusty CPC` | `Documents\Rusty CPC` | `~/Documents/Rusty CPC` |

Your ROMs go into the `roms/` subfolder. A 0.1.0 installation that already had ROMs in the old
folder (`~/.local/share/rusty-cpc/roms`, `%APPDATA%\Rusty CPC\roms` or
`~/Library/Application Support/Rusty CPC/roms`) keeps using it.

To find this folder: F12 → Media → Media folder → "Open the folder" opens it in the file manager, and its
path is written below. The menu's file browser (Insert...) also leads to your home folder and to
Downloads: a downloaded game can be inserted without moving it.

Portable version: a `media/` folder next to the executable holds everything. `--media DIR` (or the
`RUSTY_CPC_MEDIA` variable) sets a single folder, organised like the `rusty-cpc/` folder of the Pi's
SD card.

### Usage

- Open a game: double-click a `.dsk`, `.cdt`, `.tzx`, `.sna`, `.cpr` or `.zip`, drag the file onto
  the window, or `rusty-cpc game.dsk`.
- **F12** opens the menu (media, machine, keyboard, video, sound, system), **F1** the shortcut help,
  **F10** the Media menu, **Shift+F10** flips the disk.
- In a crowded folder, **Page Up** and **Page Down** move by one screen; holding these keys, the arrows or the
  gamepad's D-pad scrolls the list.
- The Media menu creates blank disks (DATA or SYSTEM) and tapes; the tape deck records (`SAVE` to
  tape, "record" choice), and the tape is written back as `.cdt` when ejected.
- The original 464 demonstration tape, "Welcome to Amsoft" (1984, included with the permission
  of Amstrad), is placed in `tapes/`: on a 464, `RUN"`, then F4 (PLAY).
- Command-line options: `rusty-cpc --help`.
- Debugging: `rusty-cpc 6128 --gdb 6128` opens a GDB protocol server on 127.0.0.1, to read and change the registers and
  the memory, set breakpoints and single-step from another program.
  It can also be opened at any time: F12 → System → Debugging
  ([details](docs/cycle-en-v/04-conception/debogage.md), in French).

## Layers

| Layer | Location | Role |
|---|---|---|
| Hypervisor | `crates/hypervisor/` | F12 pause menu, machine settings, keyboard, video, media browser, creation of disks and tapes |
| Emulator | `crates/cpc-core/`, `crates/cpc-formats/` | Z80, Gate Array, CRTC, PPI, PSG, FDC, Plus ASIC; DSK/EDSK, CDT/TZX (playback and recording), SNA, CPR, ZIP formats |
| Contract | `crates/platform-api/` | Traits that decouple the layers |
| PC front end | `hosts/desktop/` | PC application (SDL2) |
| Pi front end | `hosts/pi/` | Pi on Linux without a desktop (DRM/KMS, ALSA, evdev) |
| Shared by the front ends | `crates/host-common/` | SD card files, opening media, splash screen, timing |
| Pi system | `pi/` | SD image (Buildroot): minimal Linux kernel, `rusty-init`, partitions |

## Building

```sh
cargo test                 # emulator and hypervisor, on PC (system SDL2 on Linux and macOS; built on Windows)
cargo run --release -p rusty-cpc
```

Started from the repository, Rusty CPC uses the repository's `media/` folder. The packages are built
by GitHub Actions for each `v*` tag: see [packaging/README.md](packaging/README.md) (in French).

## Method

The project follows a **V-model**, documented in [docs/cycle-en-v/](docs/cycle-en-v/README.md)
(in French): requirements, specification, architecture and detailed design, each verified by its
test level (acceptance, system, integration, unit), with a traceability matrix.
The unit tests run again automatically after each source change
(hook `.claude/hooks/run-unit-tests.sh`).

## ROMs

The system ROMs are in [assets/roms/](assets/roms/LISEZMOI.md) (in French: checksums verified
against MAME, Amstrad's copyright notice) and included in the executable; the system tests use
them. No other media is provided. During development, put your ROMs, cartridges, tapes and disks in
`media/`, which mirrors the `rusty-cpc/` folder of the SD card. See
[media/README.md](media/README.md) (in French).

## Licence

GPL-3.0 or later: see [LICENSE](LICENSE). The Amstrad CPC system ROMs remain the property of
Amstrad (BASIC and AMSDOS: Locomotive Software) and are included with its permission; expansion
ROMs are not distributed.
