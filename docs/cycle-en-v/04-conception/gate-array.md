# CD-GA — Gate Array 40007/40010 (`crates/cpc-core/src/gate_array.rs`)

Architecture : AR-GA. Spécifications : SP-TIM-003, SP-VID-001, SP-VID-002.

## Interface
- `write(val)` : écriture sur un port dont A15=0 et A14=1 (`&7Fxx`).
- `hsync_edge(start: bool)` et `vsync_edge(start: bool)` : fronts de synchro venant du CRTC, transmis par la machine.
- `int_pending()` et `ack()` : ligne /INT du Z80 et acquittement d'interruption.
- `pen_rgb(pen)` et `border_rgb()` : couleurs XRGB courantes ; `mode()` : mode écran actif.
- `decode(byte, out)` : convertit un octet vidéo en numéros de pen, selon le mode actif.

## Éléments de conception

| ID | Élément | Test |
|---|---|---|
| CD-GA-001 | Bits 7-6 = 00 : sélection du pen. Si le bit 4 vaut 1, c'est la bordure ; sinon le pen 0-15 est donné par les bits 0-3. | `select_and_set_colour` |
| CD-GA-002 | Bits 7-6 = 01 : la couleur matérielle (bits 0-4) est affectée au pen sélectionné. Table des 32 couleurs matérielles : niveaux 0, 0x80, 0xFF par composante. | `select_and_set_colour`, `hardware_palette_levels` |
| CD-GA-003 | Bits 7-6 = 10 : bits 1-0 = mode, bit 2 = ROM basse désactivée, bit 3 = ROM haute désactivée, bit 4 = remise à zéro du compteur d'interruptions. | `rmr_rom_flags_and_mode_latch` |
| CD-GA-004 | Le nouveau mode écran ne s'applique qu'au début du HSYNC suivant. | `rmr_rom_flags_and_mode_latch` |
| CD-GA-005 | Le compteur R52 s'incrémente à chaque fin de HSYNC. Arrivé à 52, il revient à 0 et lève /INT. | `interrupt_every_52_lines` |
| CD-GA-006 | Acquittement : /INT retombe et le bit 5 de R52 est mis à 0. | `ack_clears_bit5` |
| CD-GA-007 | Synchro VSYNC : 2 HSYNC après le début de la VSYNC, R52 est remis à 0, et /INT est levée si R52 valait 32 ou plus. | `vsync_resync` |
| CD-GA-008 | Les bits 7-6 = 11 (configuration RAM, PAL du 6128) ne sont pas traités ici : la machine les transmet à la mémoire. | `ram_config_ignored` |
| CD-GA-009 | Décodage des pixels. Mode 0 : 2 pixels de 4 bits (bits 7,3,5,1 / 6,2,4,0). Mode 1 : 4 pixels de 2 bits (bits 7-i et 3-i). Mode 2 : 8 pixels de 1 bit. Mode 3 : comme le mode 0, limité à 2 bits. | `pixel_decoding` |
| CD-GA-010 | Après un reset : mode 1, les deux ROMs actives, R52 = 0, /INT inactive. | `reset_state` |
