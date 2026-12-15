# CD-KMP / CD-DSK — Clavier hôte et frontal desktop

Architecture : AR-HYP (correspondance clavier), AR-DSK. Exigences : EX-HYP-004 (en partie), EX-CTR-003, EX-APP-002 à 004.

## Correspondance clavier positionnelle (`crates/hypervisor/src/keymap.rs`)

Les codes de touche de l'hôte sont des **usages HID** (page 0x07). SDL les utilise tels quels
(`SDL_Scancode`), et le pilote USB du Pi les recevra directement : la table sert donc aux deux.

| ID | Élément | Test |
|---|---|---|
| CD-KMP-001 | Mode positionnel : chaque touche du PC donne la touche CPC située au même endroit sur le clavier UK du 6128, quel que soit l'agencement de l'hôte (AZERTY, QWERTY ou QWERTZ). | `positional_letters_and_digits` |
| CD-KMP-002 | Rangée des chiffres : Échap → ESC, `-` → `-`, `=` → `^`, Retour arrière → DEL. Rangée 2 : `[` → `@` et `]` → `[`. Rangée 3 : `;` → `:`, `'` → `;`, `#` (ISO) et `\` → `]`. Rangée 4 : `\` ISO (0x64) → `\` du CPC. | `positional_punctuation` |
| CD-KMP-003 | Touches spéciales : Entrée → RETURN, Entrée du pavé → ENTER, Ctrl → CONTROL, Alt gauche → COPY, Fin → COPY, Suppr → CLR, flèches → curseurs, pavé 0-9 → f0-f9 (les touches F du PC sont des raccourcis de l'hyperviseur, CD-HOT-001), point du pavé → f. (Verr Num allumé ; Verr Num éteint et opérateurs du pavé : CD-KBD-008). | `special_keys` |
| CD-KMP-004 | F1 à F12 sont réservées à l'hyperviseur (raccourcis CD-HOT, F11 : mode clavier CD-KBD-009, F12 : menu) et ne correspondent à aucune touche CPC. | `special_keys` |
| CD-KMP-005 | Le mode symbolique (le caractère tapé sur l'hôte donne le même caractère sur le CPC) : voir CD-KBD-004 dans [hyperviseur.md](hyperviseur.md). | — |

## Frontal desktop (`hosts/desktop`)

Depuis la phase 7, le code commun aux frontaux PC et Pi (CD-DSK-014, CD-DSK-015, CD-DSK-017, CD-DSK-019) est dans `crates/host-common` : voir [pi-linux.md](pi-linux.md) (CD-HCO).

| ID | Élément | Vérification |
|---|---|---|
| CD-DSK-001 | Ligne de commande : `rusty-cpc [464|664|6128] [--media DIR] [FICHIER]` ; `-h` ou `--help` affiche l'aide des options (fenêtre d'information sous Windows sans console), dans la langue des menus (CD-I18N-005). Les ROMs sont lues dans `roms/` (dossier choisi par CD-DSK-013) (`cpc<modèle>.rom`, `amsdos.rom`). Une archive `.zip` passée à `--disk`, `--disk-b`, `--tape`, `--sna`, `--cart` ou `--rom` est remplacée par sa première entrée du type (CD-VFS-005). | Recette REC-EMU-001 |
| CD-DSK-002 | Fenêtre SDL2 avec une texture 768 × 560 (image doublée par la session, CD-UI-003), mise à l'échelle avec bandes noires. | Recette |
| CD-DSK-003 | Audio : file SDL en i16 stéréo à 44,1 kHz, tampon de 1024 échantillons ; réserve et compensation de dérive par la session (CD-SES-009). | SYS-AUD-002 |
| CD-DSK-004 | Cadence : une trame CPC toutes les 19,968 ms, mesurée à l'horloge de l'hôte ; si `Session::audio_low()`, la trame suivante est émulée sans attendre (5 au plus d'affilée) et l'échéance est recalée. | SYS-AUD-002 |
| CD-DSK-006 | Options de test : `--frames N` quitte après N trames, `--dump F.ppm` enregistre la dernière image en PPM, `--type TEXTE` tape le texte après le démarrage. Elles servent à une vérification sans affichage (`SDL_VIDEODRIVER=dummy`). | Test de fumée |
| CD-DSK-007 | Médias en ligne de commande (phase 3) : `--disk F` (ou `--disk-a`) et `--disk-b F` pour les lecteurs A: et B: (DSK ou EDSK), `--tape F` pour une cassette CDT/TZX (insérée en lecture, le moteur reste piloté par le CPC), `--sna F` pour restaurer un snapshot au démarrage. Le rembobinage est dans le menu F12 (CD-DSK-012). | Test de fumée |
| CD-DSK-008 | À la sortie, un disque modifié est réécrit en EDSK dans son fichier ; `--save-sna F` enregistre un snapshot v2 de l'état final. | Test de fumée |
| CD-DSK-009 | Plus (phase 4) : modèles `464+` et `6128+` ; `--cart F.cpr` choisit la cartouche, par défaut `DIR/cartridges/AmstradPlus.f4.cpr`. Les touches f1-f9 du CPC (menu de la cartouche) sont sur le pavé numérique du PC, Verr Num allumé (CD-KBD-008) ; les touches F du PC sont des raccourcis (CD-HOT). | Test de fumée |
| CD-DSK-010 | `--rom F.rom` : ROM OS + BASIC de 32 Ko à la place de `DIR/roms/cpc<modèle>.rom` (versions nationales). | Test de fumée |
| CD-DSK-013 | Emplacements (`paths.rs`) : `layout(os, env, opts) -> Layout { config, data, docs }`, fonction pure. `Env` donne HOME, `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `XDG_DOCUMENTS_DIR` (lu dans `~/.config/user-dirs.dirs` s'il n'est pas dans l'environnement), APPDATA, le dossier Documents, `RUSTY_CPC_MEDIA`, le dossier de l'exécutable et le dossier courant, avec un indicateur d'existence des dossiers. Ordre : `--media`, `RUSTY_CPC_MEDIA`, `media/` à côté de l'exécutable, `./media/roms`, puis les dossiers de l'OS (SP-APP-001). Une racine unique donne `config = data = docs`. Dossiers de l'OS : `data = docs` (ROMs dans les Documents), sauf si l'ancien `roms/` du dossier de données de l'OS contient un fichier `.rom` (indicateur `has_roms` de `Env`) : `data` y reste alors. | `paths::*` |
| CD-DSK-014 | `SdFs { layout }` : sous `sd:/rusty-cpc/`, `config.ini` va dans `config`, `roms/` dans `data`, tout le reste dans `docs`. `list("/rusty-cpc")` fusionne les entrées des racines (sans doublon, `config.ini` compris). Les chemins avec `..` sont refusés. | `desktop_fs`, `sd_routing` |
| CD-DSK-015 | Premier lancement : création de `roms/`, `disks/`, `tapes/`, `cartridges/`, `snapshots/` et `screenshots/` ; écriture des notices `roms/LISEZMOI.txt`, `README.txt` et `LEEME.txt` (ROMs incluses, noms qui les remplacent ; français, anglais, espagnol), chacune si elle est absente. En racine unique (dépôt, portable), rien n'est créé hors de la racine. | `first_run` |
| CD-DSK-016 | Erreur au démarrage : le message de `Session::new` (ou de la ligne de commande) est affiché par `sdl2::messagebox`, suivi, pour une ROM choisie absente, du dossier réel des ROMs et de la notice dans la langue des menus (CD-I18N-005) ; il est aussi écrit sur la sortie d'erreur. | Recette REC-APP-003 |
| CD-DSK-017 | Fichier sans option (`media_kind(nom)`) : `.dsk` → disquette A:, `.cdt`/`.tzx` → cassette, `.sna` → snapshot, `.cpr` → cartouche (modèle 6128+ si le modèle n'est pas un Plus), `.zip` → premier type trouvé dans l'archive (disquette, cassette, snapshot, cartouche, par `Vfs::resolve`) ; autre extension → erreur. Un seul fichier positionnel. Contrairement aux options (CD-DSK-012), il ne coupe pas l'enregistrement automatique : c'est l'équivalent d'une insertion par le menu (double-clic dans le gestionnaire de fichiers). | `media_kind` |
| CD-DSK-018 | `Event::DropFile` : le fichier déposé suit CD-DSK-017 et passe par `Session::apply` (`InsertDisk(0)`, `InsertTape`, `LoadSnapshot`, `Config` avec la cartouche puis `PowerOn`). Sous macOS, l'ouverture depuis le Finder arrive aussi en `DropFile`. | Recette REC-APP-004 |
| CD-DSK-019 | Écran d'accueil : `assets/logo/splash.png`, embarqué et décodé par la crate `png`, centré sur fond du logo dans l'image de sortie, pendant 1,5 s ou jusqu'à une touche ; omis avec `--frames` (tests). Icône de fenêtre : `assets/icons/rusty-cpc-64.png` (`Window::set_icon`). | Test de fumée |
| CD-DSK-020 | Compilation : feature `static-sdl` (SDL2 compilé et lié statiquement : Windows, macOS) ; feature `gui` (Windows : pas de console, `windows_subsystem = "windows"`) ; profil `dist` (hérite de `release`, sans informations de débogage, binaire épuré) ; `build.rs` intègre `assets/icons/rusty-cpc.ico` et la version dans l'exécutable Windows (`winresource`) et, sous macOS avec `static-sdl`, lie le runtime de clang (`clang_rt.osx`, requis par SDL2). | CI (CD-PKG-001) |
| CD-DSK-021 | Démos incluses (`host_common::layout::DEMOS`, contenus par `include_bytes!` depuis `assets/demos/`) : `first_run` les écrit dans leur sous-dossier des documents (`tapes/`) seulement quand il crée ce dossier ; un dossier existant n'en reçoit pas (une démo effacée ne revient pas). L'image du Pi les copie dans `RUSTYCPC/tapes/` (`post-image.sh`). | `first_run_creates_folders`, `demos_are_the_originals` |
| CD-DSK-022 | Dossier des médias (CD-API-010, CD-API-011) : `paths::shown` donne le chemin de `Layout::docs` avec `~` pour le dossier personnel (Linux, macOS) et `?` pour un caractère hors ASCII (police du CPC) ; `paths::open_folder` lance `explorer`, `open` ou `xdg-open` sans l'attendre (un fil récupère le processus) ; `paths::places` : dossier personnel et Téléchargements (`dirs`), s'ils existent, Téléchargements omis s'il est le dossier personnel ; chemins `file:` séparés par `/` (`paths::folder_url`). | `media_folder_shown`, `browser_places` |
| CD-DSK-023 | L'attente entre deux trames se fait sur la file d'événements de SDL (`wait_event_timeout`), et non plus en dormant : chaque événement est daté à son arrivée. La dernière milliseconde, trop courte pour SDL, est dormie pour garder la cadence. | Vérification manuelle |
| CD-DSK-005 | En phase 2, provisoirement : F12 met en pause ou relance, F11 fait un reset, la fermeture de la fenêtre quitte. Les menus de l'hyperviseur arriveront en phase 5. | Recette |

## Tests système du frontal

| ID | Description |
|---|---|
| SYS-AUD-002 | Mesure en conditions réelles (outil de diagnostic `audiolog`, Batman Forever, 90 s, puis 40 s avec tous les cœurs chargés) : la file audio n'est jamais vide après le démarrage et reste au-dessus de 20 ms ; aucun son jeté. Avant correction : réserve moyenne 22 ms, vide toutes les 5 s sous charge. Après (2026-12-05, PipeWire, 12 cœurs) : réserve établie à 60 ms (minimum 38 ms au repos), sous charge minimum 25,9 ms après 5 s, aucune file vide, aucun son jeté ✅. |
