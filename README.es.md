# Rusty CPC: emulador de Amstrad CPC para PC y Raspberry Pi

[Français](README.md) · [English](README.en.md) · **Español**

<p align="center"><img src="assets/logo/rusty-cpc-logo.png" alt="Logotipo de Rusty CPC" width="320"></p>

Una emulación exacta de los Amstrad CPC464, CPC664, CPC6128, 464+ y 6128+, como aplicación para
Windows, macOS y Linux, y como imagen SD para Raspberry Pi 4 y 5 que arranca directamente en el CPC,
como en aquella época. Lo que viene después se describe en la [hoja de ruta](docs/feuille-de-route.md)
(en francés).

## Instalación

Los paquetes de cada versión están en la página
[Releases](https://github.com/Artemia76/rusty-cpc/releases):

| Sistema | Paquete |
|---|---|
| Windows 10/11 (64 bits) | `Rusty-CPC-<version>-setup.exe` (instalador), o `…-windows-portable.zip` (versión portátil) |
| macOS 11 y posteriores (Intel y Apple Silicon) | `Rusty-CPC-<version>-macos.dmg`: arrastrar Rusty CPC a Aplicaciones |
| Debian, Ubuntu, Raspberry Pi OS | `rusty-cpc_<version>-1_amd64.deb` o `_arm64.deb`: `sudo apt install ./rusty-cpc_….deb` |
| Otros Linux | `rusty-cpc-<version>-x86_64.AppImage` o `-aarch64.AppImage`: hacerlo ejecutable y lanzarlo |
| Arch Linux | PKGBUILD del repositorio (ver más abajo), o la AppImage |
| Raspberry Pi 4 y 5 (tarjeta SD) | `rusty-cpc-<version>-pi.img.xz`: ver más abajo |

**Raspberry Pi**: escribir la imagen en una tarjeta SD con Raspberry Pi Imager (elegir una imagen
personalizada). Volver a poner la tarjeta en el PC: la partición `RUSTYCPC` se abre en cualquier
sistema; copiar en ella, si se desea, discos y cintas (instrucciones en `LEEME.txt`). La Pi arranca
directamente en el CPC; F12 abre el mismo menú que en el PC, con «Apagar».

**Arch Linux**: los paquetes AUR `rusty-cpc` y `rusty-cpc-bin` aún no están publicados (creación de
cuentas AUR suspendida). Mientras tanto, sus PKGBUILD se instalan desde el repositorio, con pacman:

```sh
git clone https://github.com/Artemia76/rusty-cpc
cd rusty-cpc/packaging/aur/rusty-cpc-bin   # binario de la versión publicada
# o: cd rusty-cpc/packaging/aur/rusty-cpc   # compilado desde las fuentes
makepkg -si
```

Los paquetes aún no están firmados:
- **Windows**: SmartScreen muestra «Windows protegió su PC»: «Más información» y luego «Ejecutar de
  todas formas».
- **macOS**: en el primer arranque, Gatekeeper se niega a abrir la aplicación: Ajustes del Sistema →
  Privacidad y seguridad → «Abrir igualmente» (o, en un terminal:
  `xattr -dr com.apple.quarantine "/Applications/Rusty CPC.app"`).

### Dónde están los archivos

Las ROMs del sistema del CPC vienen incluidas, con el permiso de Amstrad: 464, 664 y 6128 en inglés,
6128 en francés y en español, cartucho del sistema de los 464+ y 6128+ en inglés y en francés. El
idioma sigue al teclado del sistema (francés para un teclado francés, inglés en los demás casos) y se
cambia en el menú Máquina (F12). En el primer arranque, Rusty CPC crea sus carpetas; una ROM colocada
en `roms/` con el nombre esperado sustituye a la incluida (lista en `roms/LEEME.txt`, en francés
`LISEZMOI.txt`, en inglés `README.txt`).

Los menús del emulador están en español, francés o inglés: por defecto en el idioma del sistema, se
cambia en Sistema → Idioma de menús (F12).

| | Linux | Windows | macOS |
|---|---|---|---|
| Configuración (`config.ini`) | `~/.config/rusty-cpc` | `%APPDATA%\Rusty CPC` | `~/Library/Application Support/Rusty CPC` |
| ROMs, discos, cintas, cartuchos, snapshots, capturas | `~/Documents/Rusty CPC` | `Documentos\Rusty CPC` | `~/Documents/Rusty CPC` |

Sus ROMs van en la subcarpeta `roms/`. Una instalación 0.1.0 que ya tenía ROMs en la antigua carpeta
(`~/.local/share/rusty-cpc/roms`, `%APPDATA%\Rusty CPC\roms` o
`~/Library/Application Support/Rusty CPC/roms`) sigue usándola.

Para encontrar esta carpeta: F12 → Medios → Carpeta de medios → «Abrir la carpeta» la abre en el gestor de
archivos, y su ruta aparece debajo. El navegador de archivos del menú (Insertar...) lleva también a
la carpeta personal y a Descargas: un juego descargado se inserta sin moverlo.

Versión portátil: una carpeta `media/` junto al ejecutable lo contiene todo. `--media DIR` (o la
variable `RUSTY_CPC_MEDIA`) impone una carpeta única, organizada como la carpeta `rusty-cpc/` de la
tarjeta SD de la Pi.

### Uso

- Abrir un juego: doble clic en un `.dsk`, `.cdt`, `.tzx`, `.sna`, `.cpr` o `.zip`, arrastrar el
  archivo a la ventana, o `rusty-cpc juego.dsk`.
- **F12** abre el menú (medios, máquina, teclado, vídeo, sonido, sistema), **F1** la ayuda de los
  atajos, **F10** el menú Medios, **Mayús+F10** da la vuelta al disco.
- En una carpeta muy llena, **Re Pág** y **Av Pág** avanzan una pantalla; mantener pulsadas estas teclas, las
  flechas o la cruceta del mando desplaza la lista.
- El menú Medios crea discos (DATA o SYSTEM) y cintas vírgenes; la pletina graba (`SAVE` en cinta,
  opción «grabación»), y la cinta se reescribe en `.cdt` al expulsarla.
- La cinta de demostración original de los 464, «Welcome to Amsoft» (1984, incluida con el permiso
  de Amstrad), se coloca en `tapes/`: en un 464, `RUN"` y luego F4 (PLAY).
- Opciones de línea de comandos: `rusty-cpc --help`.
- Depuración: `rusty-cpc 6128 --gdb 6128` abre un servidor con el protocolo GDB en 127.0.0.1, para leer y modificar los
  registros y la memoria, poner puntos de parada y avanzar paso a paso desde otro programa.
  También se abre en cualquier momento: F12 → Sistema → Depuración
  ([detalles](docs/cycle-en-v/04-conception/debogage.md), en francés).

## Capas

| Capa | Ubicación | Función |
|---|---|---|
| Hipervisor | `crates/hypervisor/` | Menú de pausa F12, configuración de la máquina, teclado, vídeo, navegador de medios, creación de discos y cintas |
| Emulador | `crates/cpc-core/`, `crates/cpc-formats/` | Z80, Gate Array, CRTC, PPI, PSG, FDC, ASIC de los Plus; formatos DSK/EDSK, CDT/TZX (lectura y grabación), SNA, CPR, ZIP |
| Contrato | `crates/platform-api/` | Traits que desacoplan las capas |
| Interfaz PC | `hosts/desktop/` | Aplicación de PC (SDL2) |
| Interfaz Pi | `hosts/pi/` | Pi con Linux sin escritorio (DRM/KMS, ALSA, evdev) |
| Común a las interfaces | `crates/host-common/` | Archivos de la tarjeta SD, apertura de medios, pantalla de inicio, ritmo |
| Sistema de la Pi | `pi/` | Imagen SD (Buildroot): núcleo Linux mínimo, `rusty-init`, particiones |

## Compilación

```sh
cargo test                 # emulador e hipervisor, en PC (SDL2 del sistema en Linux y macOS; compilado en Windows)
cargo run --release -p rusty-cpc
```

Lanzado desde el repositorio, Rusty CPC usa la carpeta `media/` del repositorio. Los paquetes los
produce GitHub Actions con cada etiqueta `v*`: ver [packaging/README.md](packaging/README.md)
(en francés).

## Método

El proyecto sigue un **ciclo en V**, documentado en [docs/cycle-en-v/](docs/cycle-en-v/README.md)
(en francés): requisitos, especificación, arquitectura y diseño detallado, cada uno verificado por su
nivel de prueba (aceptación, sistema, integración, unitaria), con una matriz de trazabilidad.
Las pruebas unitarias se relanzan automáticamente tras cada modificación del código
(hook `.claude/hooks/run-unit-tests.sh`).

## ROMs

Las ROMs del sistema están en [assets/roms/](assets/roms/LISEZMOI.md) (en francés: huellas
verificadas con MAME, mención de los derechos de Amstrad) e incluidas en el ejecutable; las pruebas
del sistema las usan. No se proporciona ningún otro medio. Durante el desarrollo, coloque sus ROMs,
cartuchos, cintas y discos en `media/`, que refleja la carpeta `rusty-cpc/` de la tarjeta SD. Ver
[media/README.md](media/README.md) (en francés).

## Licencia

GPL-3.0 o posterior: ver [LICENSE](LICENSE). Las ROMs del sistema de los Amstrad CPC siguen siendo
propiedad de Amstrad (BASIC y AMSDOS: Locomotive Software) y se incluyen con su permiso; las ROMs de
expansión no se distribuyen.
