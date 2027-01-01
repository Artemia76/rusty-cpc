# CD-CRTC — CRTC 6845 (`crates/cpc-core/src/crtc.rs`)

Architecture : AR-CRTC. Spécifications : SP-TIM-001, SP-MAC-004.

## Interface
- `select(reg)`, `write(val)`, `read_reg() -> u8`, `read_status() -> u8` : ports `&BCxx` à `&BFxx`.
- `tick()` : avance d'un caractère (1 µs). Renvoie un état `CrtcOut { ma, ra, disp, hsync, vsync }`.

## Éléments de conception

| ID | Élément | Test |
|---|---|---|
| CD-CRTC-001 | 18 registres avec masques : R0-R3 sur 8 bits, R4 sur 7, R5 sur 5, R6-R7 sur 7, R8 sur 8, R9 sur 5, R10 sur 7, R11 sur 5, R12 sur 6, R13 sur 8, R14 sur 6, R15 sur 8. | `register_masks` |
| CD-CRTC-002 | Le compteur horizontal HCC revient à 0 après avoir atteint R0. Une ligne dure donc R0+1 µs. | `default_timing_frame` |
| CD-CRTC-003 | HSYNC devient active quand HCC = R2 et dure R3 & 0x0F caractères ; une largeur de 0 signifie aucun HSYNC. | `hsync_position_width` |
| CD-CRTC-004 | Le compteur de raster VLC revient à 0 après avoir atteint R9, et le compteur de rangées VCC est alors incrémenté. La trame se termine après la rangée R4, suivie de R5 lignes d'ajustement. | `default_timing_frame` |
| CD-CRTC-005 | VSYNC devient active quand VCC = R7, au début d'une rangée. Sa durée vaut 16 lignes sur les types 1 et 2 ; sur les types 0, 3 et 4, elle vaut R3 >> 4, avec 0 compté comme 16. | `vsync_width_by_type` |
| CD-CRTC-006 | Affichage actif (DISP) quand HCC < R1 et que la fin d'affichage verticale n'est pas atteinte. Celle-ci est une bascule : activée dès que VCC = R6 (égalité testée à chaque caractère), remise à zéro seulement au début de la trame CRTC suivante. Relever R6 après la coupure ne rallume donc pas l'affichage (démo Amiga Demo 4), et abaisser R6 sous VCC ne le coupe pas. | `display_enable`, `display_end_latch`, SYS-VID-003 |
| CD-CRTC-007 | Adresse MA : en début de trame, MA vaut R12:R13. Pour chaque caractère, MA = début de rangée + HCC. À la fin de la dernière ligne d'une rangée, le début de rangée avance de R1. | `memory_address_progression` |
| CD-CRTC-008 | Lecture des registres. Type 0 : R12-R17 lisibles, R12/R13 renvoient 0 sur le type 1, les autres registres renvoient 0. Le port d'état (`&BExx`) n'existe que sur le type 1 (bit 5 = VBLANK, la bascule de CD-CRTC-006) ; ailleurs il renvoie 0xFF. | `register_read_by_type`, `display_end_latch` |
| CD-CRTC-009 | Adresse vidéo, calculée par la machine : `((MA & 0x3000) << 2) | ((RA & 7) << 11) | ((MA & 0x3FF) << 1)`, plus l'octet suivant. | `video_address` (machine) |

_Les finesses propres à chaque type (rupture, R0 = 0, ajustement R5 en cours de trame, R8 skew…) sont reportées en phase 3, une fois les suites de tests CRTC disponibles._
