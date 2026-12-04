# Matrice de traçabilité

Exigence → spécification → conception → tests. Mise à jour à chaque phase.

| Exigence | Spécification | Conception | Tests unitaires | Intégration / système | Recette | État |
|---|---|---|---|---|---|---|
| EX-EMU-003 Z80 exact | SP-TIM-002 | CD-Z80-001 à 008 | `z80::tests::*` | zexdoc, zexall, z80test ×4 | REC-EMU-003 | ✅ vérifié |
| EX-EMU-004 Timing µs | SP-TIM-001 à 004 | CD-Z80-009 à 011, CD-GA, CD-CRTC | `cpc_instruction_timings`, `gate_array::*`, `crtc::*` | INT-002 ✅, INT-004 ✅ | REC-EMU-004 | 🟡 bases OK, démos en phase 3 |
| EX-EMU-001 464/664/6128 | SP-MAC-001 à 005, SP-VID-*, SP-INP-* | CD-GA, CD-CRTC, CD-PPI, CD-PSG, CD-MEM, CD-MAC | 47 TU (`cpc-core`, `hypervisor`) | INT-001 à 003 ✅, SYS-MAC-003 ✅ (×3 modèles) | REC-EMU-001 🟡 | 🟡 recette manuelle à faire |
| EX-EMU-008 Son AY | SP-AUD-001 | CD-PSG | `psg::*` (7 TU) | — | REC-EMU-008a ⬜ | 🟡 écoute à faire |
| EX-PLT-006 Clavier/joystick | SP-INP-001, 002 | CD-PPI, CD-MAC, CD-KMP | `keymap::*`, `char_to_key_table` | INT-003 ✅ | REC-PLT-006 | 🟡 clavier PC OK ; USB Pi en phase 7 |
| EX-EMU-005/006/007 Médias | (phase 3) | (phase 3) | | | | ⬜ phase 3 |
| EX-EMU-002 Plus | SP-MAC-006 | (phase 4) | | | | ⬜ phase 4 |
| EX-HYP-* | (phase 5) | | | | | ⬜ phase 5 |
| EX-PLT-001 à 005, EX-NET-* | (phases 6 à 9) | | | | | ⬜ |
