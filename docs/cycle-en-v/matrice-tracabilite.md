# Matrice de traçabilité

Exigence → spécification → conception → tests. Mise à jour à chaque phase.

| Exigence | Spécification | Conception | Tests unitaires | Intégration / système | Recette | État |
|---|---|---|---|---|---|---|
| EX-EMU-003 Z80 exact | SP-TIM-002 | CD-Z80-001 à 008 | `z80::tests::*` | zexdoc, zexall, z80test ×4 | REC-EMU-003 | ✅ vérifié |
| EX-EMU-004 Timing µs | SP-TIM-001 à 005 | CD-Z80-009 à 011, CD-GA, CD-CRTC, CD-MAC-012 | `cpc_instruction_timings`, `gate_array::*`, `crtc::*`, `monitor_flywheel` | INT-002 ✅, INT-004 ✅, INT-029 ✅, INT-030 ✅, SYS-VID-001 ✅, SYS-VID-003 ✅, SYS-VID-004 ✅ | REC-EMU-004 | 🟡 bases OK, démos en phase 3 |
| EX-EMU-001 464/664/6128 | SP-MAC-001 à 005, SP-MAC-007, SP-VID-*, SP-INP-* | CD-GA, CD-CRTC, CD-PPI, CD-PSG, CD-MEM, CD-MAC | 47 TU (`cpc-core`, `hypervisor`) | INT-001 à 003 ✅, SYS-MAC-003 ✅ (×3 modèles), SYS-MAC-006 ✅ (ROMs FR et SV) | REC-EMU-001 🟡 | 🟡 recette manuelle à faire |
| EX-EMU-008 Son AY | SP-AUD-001 | CD-PSG | `psg::*` (7 TU) | — | REC-EMU-008a ⬜ | 🟡 écoute à faire |
| EX-EMU-008 Son continu | SP-AUD-003 | CD-SES-009, CD-DSK-003, CD-DSK-004 | `audio_rate_control` | INT-020, SYS-AUD-002 ✅ | REC-EMU-008b ⬜ | 🟡 mesuré ; écoute à faire |
| EX-PLT-006 Clavier/joystick | SP-INP-001 à 003 | CD-PPI, CD-MAC, CD-KMP, CD-KBD-011, CD-SES-014, CD-DSK-023, CD-API-012 | `keymap::*`, `char_to_key_table`, `dated_events` | INT-003 ✅, INT-028 ✅ | REC-PLT-006 🟡 | 🟡 clavier PC OK ; clavier et manette USB sur Pi 4 OK, branchement à chaud à recetter |
| EX-EMU-005 Disquettes | SP-MED-001 | CD-FMT-001 à 006, CD-FDC-001 à 010, CD-MAC-012 | `dsk::*` (5 TU), `fdc::*` (9 TU) | INT-006 ✅, SYS-MED-001 ✅, SYS-MED-004 ✅ | REC-EMU-005 🟡 | 🟡 protections à éprouver sur de vrais jeux |
| EX-EMU-006 Cassettes | SP-MED-002, SP-AUD-002 | CD-FMT-010 à 017, CD-TAP-001 à 006, CD-PSG-009 | `tzx::*` (9 TU), `tape::*` (4 TU), `tape_crosstalk`, `crosstalk_input` | INT-005 ✅, INT-014 ✅, SYS-MED-002 ✅, SYS-MED-005 ✅, SYS-MED-006 ✅ | REC-EMU-006 🟡 | 🟡 jouabilité et niveau du son de chargement à vérifier |
| EX-EMU-007 Snapshots | SP-MED-003 | CD-FMT-020 à 022, CD-SNA-001 | `sna::*` (3 TU), `snapshot_round_trip` | SYS-MED-003 ✅ | REC-EMU-007 ✅ | ✅ vérifié |
| EX-EMU-002 Plus | SP-MAC-006, SP-PLS-001 à 004 | CD-ASIC-001 à 010, CD-MEM-010, CD-MEM-011, CD-PLS-001 à 004, CD-FMT-030/031 | `asic::*` (7 TU), `plus_rom_mapping`, `cpr::*` (2 TU), `model_profiles` | INT-007 ✅, INT-008 ✅, SYS-PLS-001 à 003 ✅ | REC-EMU-002 🟡 | 🟡 son DMA et tests ASIC de référence à faire |
| EX-EMU-010 Multiface II | SP-EXT-001 | CD-MF2-001 à 011 | `multiface_*` | INT-017, SYS-MF2-001 | REC-EMU-010 🟡 | 🟡 fonctionne en jeu ; sauvegarde sur disquette à essayer |
| EX-HYP-001 à 007 Hyperviseur | SP-HYP-001 à 007 | CD-API, CD-KBD, CD-CFG, CD-VFS, CD-UI, CD-MNU, CD-SES, CD-HOT | `config::*`, `vfs::*`, `keyboard::*` (7 TU), `ui::*`, `menu::*`, `desktop_fs` | INT-009 ✅, INT-010 ✅, INT-011 ✅, INT-012 ✅, INT-013 ✅, INT-015 ✅, INT-016 ✅, INT-036 ✅, SYS-HYP-003 ✅, SYS-HYP-001 ✅, SYS-HYP-002 ✅ | REC-HYP-001 à 007 🟡 | 🟡 essais interactifs à faire |
| EX-HYP-008 Médias en ZIP | SP-HYP-008 | CD-FMT-050 à 053, CD-VFS-004, CD-VFS-005 | `zip::*`, `vfs_zip_*` | INT-018 | REC-HYP-008 ⬜ | 🟡 codé et testé ; essai interactif à faire |
| EX-HYP-003/007 Retourner la disquette | SP-HYP-003, SP-HYP-007 | CD-VFS-006, CD-SES-008, CD-HOT-013 | `disk_sides` | INT-019 | REC-HYP-009 ⬜ | 🟡 codé et testé ; essai interactif à faire |
| EX-HYP-003 Médias vierges et enregistrement cassette, menu F12 | SP-HYP-003, SP-MED-002 | CD-MNU-001 à 006, CD-UI-002, CD-SES-010, CD-SES-011, CD-TAP-006, CD-FMT-017 | `records_written_levels`, `write_roundtrip`, `new_media_dialog`, `drive_page`, `line_layout` | INT-022 ✅, INT-023 ✅, SYS-MED-006 ✅ | REC-HYP-010 ✅ | ✅ vérifié |
| EX-HYP-009 Manettes USB | SP-HYP-009 | CD-API-008, CD-KBD-006, CD-PAD-001 à 005, CD-DSK-020, CD-PI-010 | `pad_state_roles`, `slots_assign_and_free`, `sdl_roles`, `evdev_roles`, `joystick_mapping`, `keyboard_page_pads` | INT-024 ✅ | REC-HYP-011 🟡 | 🟡 une manette sur PC et Pi 4 ; deux manettes à recetter |
| EX-PLT-001 à 005, EX-PLT-007, EX-PLT-008 Pi | SP-PI-001 à 008, SP-PI-010 | CD-HCO-001 à 004, CD-PI-001 à 011, CD-API-006, CD-PIS-001 à 011 | `atomic_write`, `pacer::*`, `pick_mode`, `fit`, `blit`, `evdev_to_hid`, `pad_state`, `exit_code` | INT-021 | REC-PLT-001, 004 à 006, 008 🟡 ; REC-PLT-003 ❌ ; REC-PLT-002, 007 ⬜ | 🟡 Pi 4 en service ; démarrage 9 s au lieu de 3 s ; Pi 5, coupure de courant à recetter |
| EX-NET-004/005 Wi-Fi, DHCP | SP-PI-009 | CD-PIS-006, CD-PIS-008 | | | REC-NET-004 ⬜ | ⬜ phase 7 |
| EX-NET-001 à 003, EX-NET-006/007 Fichiers, interface web | | | | | | ⬜ phase 10 |
| EX-BOX-* Boîtier | | | | | | ⬜ phase 9 |
| EX-APP-001/002 Application PC | SP-HYP-*, SP-APP-005 | CD-DSK-011/012, CD-DSK-019/020, CD-PKG-001 à 009 | `desktop_fs` | tests de fumée, CI | REC-APP-001/002 ⬜ | 🟡 phase 6 en cours |
| EX-APP-003 Emplacements par OS | SP-APP-001 à 003 | CD-DSK-013 à 016, CD-VFS-003 | `paths::*`, `sd_routing`, `first_run` | | REC-APP-003 ⬜ | 🟡 phase 6 en cours |
| EX-APP-004 Ouverture de fichiers | SP-APP-004 | CD-DSK-017/018, CD-PKG-004 | `media_kind` | | REC-APP-004 ⬜ | 🟡 phase 6 en cours |
| EX-APP-005 Paquets automatiques | SP-APP-006 | CD-PKG-001/002/008 | | CI | REC-APP-005 ⬜ | 🟡 phase 6 en cours |
| EX-APP-006 ROMs système incluses, langue | SP-APP-007, SP-MAC-007 | CD-ROM-001 à 005, CD-KBD-002, CD-CFG-001, CD-SES-001 | `embedded_roms_match_table`, `names_by_model_and_language`, `language_auto`, `language_and_version`, `charsets_of_included_roms`, `help_page` | INT-025 ✅, SYS-HYP-002 ✅, SYS-MAC-006 ✅ (f3, s3), SYS-PLS-001 à 003 ✅ | REC-APP-006 ⬜ | 🟡 recette à jouer |
| EX-APP-007 Menus en français, anglais, espagnol | SP-APP-008 | CD-I18N-001 à 005, CD-API-009, CD-CFG-001, CD-MNU-001, CD-DSK-001, CD-PI-011 | `table_is_consistent`, `templates`, `every_page_translated`, `help_page`, `ui_language_auto`, `errors_explained`, `host_table_is_consistent`, `readme_in_each_language`, `early_language` | INT-026 ✅ | REC-APP-007 ⬜ | 🟡 recette à jouer |
| EX-APP-008 Médias de démonstration d'Amstrad | SP-APP-009 | CD-DSK-021, CD-DSK-015, CD-PIS-005 | `demos_are_the_originals`, `first_run_creates_folders` | SYS-MED-007 ✅ | REC-APP-008 ⬜ | 🟡 recette à jouer |
| EX-APP-009 Dossier des médias facile à trouver | SP-APP-010 | CD-API-010, CD-API-011, CD-MNU-001, CD-MNU-003, CD-MNU-007, CD-MNU-008, CD-DSK-022, CD-VFS-001 | `media_folder_lines`, `picker_places`, `media_folder_shown`, `browser_places`, `paths` | INT-027 ✅ | REC-APP-009 ⬜ | 🟡 recette à jouer |
| EX-DBG-001 à 004 Débogage à distance | SP-DBG-001 à 008 | CD-DBG-001 à 008, 010 à 016, 020 à 024, CD-API-013, CD-MNU-009 | `debug::*`, `register_packet`, `short_pause_loses_no_frame`, `debug_page`, `stopped_server_frees_port` | INT-031 à 035 ✅ | REC-DBG-001 à 004 ✅ | ✅ vérifié |
