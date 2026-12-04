# Matrice de traçabilité

Exigence → spécification → conception → tests. Mise à jour à chaque phase.

| Exigence | Spécification | Conception | Tests unitaires | Intégration / système | Recette | État |
|---|---|---|---|---|---|---|
| EX-EMU-003 Z80 exact | SP-TIM-002 | CD-Z80-001 à 008 | `z80::tests::*` | zexdoc, zexall, z80test ×4 | REC-EMU-003 | ✅ vérifié |
| EX-EMU-004 Timing µs | SP-TIM-001 à 004 | CD-Z80-009 à 011, CD-GA, CD-CRTC | `cpc_instruction_timings` | INT-002, INT-004, SYS-TIM-* | REC-EMU-004 | 🟡 Z80 seul |
| EX-EMU-001 464/664/6128 | SP-MAC-001 à 005, SP-VID-*, SP-INP-* | CD-GA, CD-CRTC, CD-PPI, CD-PSG, CD-MEM, CD-MAC | (phase 2) | INT-001 à 003, SYS-MAC-* | REC-EMU-001 | ⬜ phase 2 |
| EX-EMU-008 Son AY | SP-AUD-001 | CD-PSG | (phase 2) | SYS-AUD-001 | REC-EMU-008 | ⬜ phase 2 |
| EX-PLT-006 Clavier/joystick | SP-INP-001, 002 | CD-PPI, CD-MAC | (phase 2) | INT-003 | REC-PLT-006 | ⬜ phase 2 |
| EX-EMU-005/006/007 Médias | (phase 3) | (phase 3) | | | | ⬜ phase 3 |
| EX-EMU-002 Plus | SP-MAC-006 | (phase 4) | | | | ⬜ phase 4 |
| EX-HYP-* | (phase 5) | | | | | ⬜ phase 5 |
| EX-PLT-001 à 005, EX-NET-* | (phases 6 à 9) | | | | | ⬜ |
