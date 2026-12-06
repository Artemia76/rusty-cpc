# CD-KBD / CD-CFG / CD-VFS / CD-UI / CD-MNU / CD-SES — Hyperviseur commun (`crates/hypervisor`)

Architecture : AR-HYP, AR-API, AR-DSK. Exigences : EX-HYP-001 à 006, EX-APP-001, EX-CTR-004.
Spécification : SP-HYP-001 à 007.

L'hyperviseur est `no_std` + `alloc` et ne parle au matériel que par `platform-api` : il est identique sur
PC et sur Pi. Il possède la machine émulée (`Session`) ; l'hôte ne fait
qu'appeler `Session::frame()` une fois par trame et cadencer la boucle.

## Contrat de plate-forme (`platform-api`)

| ID | Élément | Test |
|---|---|---|
| CD-API-001 | `InputEvent::Quit` : l'utilisateur ferme l'application (fenêtre du PC). | INT-009 |
| CD-API-003 | `Input::host_layout()` : agencement du clavier de l'hôte (`us`, `uk`, `fr`, `de`) s'il est connu, sinon `None`. Le frontal PC le déduit de la table de SDL : la touche Q donne `a` → `fr`, la touche Y donne `z` → `de`, la touche ISO « # » donne `#` → `uk`, sinon `us`. | INT-011 |
| CD-API-005 | `Video::set_display(scale, fullscreen)` : taille de la fenêtre (×1 = 768 × 560, ×2 = 1536 × 1120) et plein écran, demandés par l'hyperviseur au démarrage et à chaque changement. Le plein écran garde les proportions de l'image (bandes noires). Une plate-forme sans fenêtre (Pi) ignore `scale` et choisit son mode plein écran (feuille de route, phases 7 et 9). | INT-013 |
| CD-API-004 | `Input::num_lock()` : état de Verr Num de l'hôte s'il est connu (le frontal PC lit l'état des modificateurs de SDL). Sinon l'hyperviseur le suit lui-même : allumé au départ, basculé à chaque appui sur Verr Num (usage 0x53). | `keypad_num_lock` |
| CD-API-002 | `Video::size()` vaut 768 × 560 sur toutes les cibles ; une autre taille reçoit l'image mise à l'échelle au plus proche voisin. | `output_filters` |
| CD-API-006 | `Platform::power_menu()` : entrées « Eteindre » et « Redemarrer » sur Pi. Voir [pi-linux.md](pi-linux.md). | `menu::*` |

## Clavier (`keyboard.rs`)

| ID | Élément | Test |
|---|---|---|
| CD-KBD-001 | Tables du firmware : dans la ROM de l'OS, la table « normale » commence par la suite indépendante de la langue &F0 &F3 &F1 &89 &86 &83 &8B &8A &F2 &E0 &87 &88 &85 &81 &82 &80 &10 ; elle compte 80 octets (un par numéro de touche k, ligne k / 8, bit k mod 8) et la table « SHIFT » la suit. | `rom_tables_found` |
| CD-KBD-002 | Jeu de caractères national déduit de la table normale : français si les touches 64-65 donnent `&{`, suédois si la touche 17 donne `~`, anglais sinon. Correspondances : français à→`@`, ç→`\`, é→`{`, ù→`\|`, è→`}` ; suédois (ISO 646-SE) Ä→`[`, Ö→`\`, Å→`]`, ä→`{`, ö→`\|`, å→`}`, é→`` ` ``, ü→`~`, É→`@`, Ü→`^`. | `national_charsets` |
| CD-KBD-003 | Agencements de l'hôte (usage HID + SHIFT + AltGr → caractère) : QWERTY US, QWERTY UK, AZERTY FR, QWERTZ DE, pour les lettres, la rangée des chiffres et la ponctuation principale. Le réglage `auto` (par défaut) prend l'agencement annoncé par la plate-forme (CD-API-003), sinon QWERTY US ; le menu affiche l'agencement retenu. | `host_layouts`, INT-011 |
| CD-KBD-004 | Mode symbolique : le caractère produit par la touche hôte est cherché dans la table normale (sans SHIFT), puis dans la table SHIFT (avec SHIFT) ; la touche CPC trouvée est appuyée et le SHIFT du CPC est forcé tant qu'elle reste appuyée, puis l'état réel du SHIFT est rétabli. Le firmware lit SHIFT avec une trame de retard : si la touche demande un état de SHIFT différent de celui de la trame précédente, le SHIFT est changé d'abord et la touche n'est appuyée qu'à la trame suivante (sinon Maj + « ; » d'un AZERTY donnerait « > » au lieu de « . »). Les touches sans caractère (flèches, Entrée, Échap, Retour arrière, Tab, F1-F10, Ctrl, Copy) restent positionnelles. Un caractère introuvable n'appuie rien. | `symbolic_typing`, `forced_shift_precedes_key` |
| CD-KBD-005 | Mode positionnel : correspondance par position (CD-KMP-001 à 003), inchangée. | `positional_mode` |
| CD-KBD-006 | Joystick : la manette 0 pilote la ligne 9 et la manette 1 la ligne 6 (bits 0-3 haut, bas, gauche, droite ; 4 feu 1 ; 5 feu 2). Option « joystick au clavier » : flèches → directions, Ctrl droit → feu 1, Maj droite → feu 2 (ces touches ne vont plus au clavier du CPC). | `joystick_mapping` |
| CD-KBD-008 | Pavé numérique, dans les deux modes. Verr Num allumé : chiffres → f0-f9 du pavé du CPC (des chiffres en BASIC), « . » → f., Entrée → ENTER. Verr Num éteint : 8, 2, 4, 6 → curseurs ; 5 → COPY ; « . » → CLR ; Entrée → ENTER ; 0, 1, 3, 7, 9 → rien. Les touches `+ - * /` donnent toujours leur caractère, cherché dans les tables de la ROM (SHIFT forcé si besoin, CD-KBD-004), y compris en mode positionnel. | `keypad_num_lock`, `keypad_operators` |
| CD-KBD-009 | F11 (usage 0x44, réservé à l'hyperviseur) bascule entre les modes symbolique et positionnel, en marche comme en pause ; toutes les touches sont relâchées ; le mode choisi s'affiche 2 s (CD-UI-004) et est enregistré (CD-CFG-003). | INT-012 |
| CD-KBD-007 | Les événements sont regroupés par trame : une touche appuyée puis relâchée entre deux trames reste appuyée pendant une trame. | `short_press_latched` |

## Configuration (`config.rs`)

| ID | Élément | Test |
|---|---|---|
| CD-CFG-001 | Fichier INI : sections `[machine]` (model, rom, cartridge), `[roms]` (slot0 à slot15 : ROMs d'extension, seuls les slots occupés sont écrits), `[media]` (disk_a, disk_b, tape), `[keyboard]` (layout = auto/us/uk/fr/de, mode = positional/symbolic, joystick_keys = on/off), `[video]` (monitor = colour/green, scanlines = on/off, scale = 1/2, fullscreen = on/off), `[audio]` (volume = 0-10, stereo = on/off, tape_sound = on/off, défaut on : son de la cassette du 464, SP-AUD-002). Commentaires `;` et `#`, espaces ignorés ; clé inconnue ignorée ; valeur invalide → valeur par défaut. L'écriture puis la relecture redonnent la même configuration. | `ini_round_trip`, `ini_tolerant` |
| CD-CFG-003 | Rémanence : toute modification de la configuration (réglage du menu, F11, média inséré ou éjecté, ROM, cartouche, modèle) est enregistrée aussitôt dans `config.ini`. L'hôte peut couper cet enregistrement automatique (frontal PC lancé avec des options de ligne de commande, CD-DSK-012) ; « Sauver la configuration » reste disponible. Le mode clavier par défaut est **symbolique**. | INT-012 |
| CD-CFG-002 | Emplacement : `sd:/rusty-cpc/config.ini`. Chargée au démarrage (absente → valeurs par défaut), sauvée par le menu Système. | INT-010 |

## Fichiers (`vfs.rs`)

| ID | Élément | Test |
|---|---|---|
| CD-VFS-001 | Chemins `schéma:/chemin` ; le système de fichiers est choisi par son schéma (`sd` par défaut). Parent d'un chemin, jonction de noms. | `paths` |
| CD-VFS-002 | Listes du navigateur : dossiers d'abord, puis fichiers filtrés par extension (disques `dsk` ; cassettes `cdt`, `tzx` ; cartouches `cpr`, `bin` ; snapshots `sna` ; ROMs `rom`), triés sans tenir compte de la casse. | `listing_filter_sort` |
| CD-VFS-003 | Frontal PC : le schéma `sd` monte comme `sd:/rusty-cpc/` les dossiers de l'utilisateur choisis par CD-DSK-013 et répartis par CD-DSK-014 (lecture et écriture) ; le schéma `file` donne accès aux chemins absolus de l'hôte (fichiers de la ligne de commande). | `desktop_fs` |
| CD-VFS-004 | Archives ZIP comme dossiers : dans un chemin, l'élément qui finit par `.zip` (sans tenir compte de la casse) désigne une archive, et la suite est un chemin dans l'archive (`sd:/rusty-cpc/disks/jeu.zip/jeu.dsk`). `read` extrait l'entrée ; `list` donne le contenu d'un dossier de l'archive, comme un dossier ordinaire ; `write` réécrit l'archive avec l'entrée remplacée (CD-FMT-052), ce qui sert à la réécriture d'une disquette modifiée. `browse` présente les archives comme des dossiers, quel que soit leur contenu. Pas d'archive dans une archive. | `vfs_zip_paths`, `vfs_zip_browse`, INT-018 |
| CD-VFS-005 | `Vfs::resolve(chemin, type)` : si le chemin désigne une archive (il finit par `.zip`), renvoie le chemin de sa première entrée du type, sous-dossiers compris, les noms complets étant triés sans tenir compte de la casse (absente : `NotFound`) ; sinon le chemin inchangé. Utilisé pour les fichiers de la ligne de commande du frontal PC (CD-DSK-001). | `vfs_zip_resolve` |
| CD-VFS-006 | Faces d'un même jeu : deux noms de fichiers sont voisins si, sans tenir compte de la casse, ils ne diffèrent que par un passage central de 1 à 3 caractères de chaque côté (« Barbarian » et « Barbarian II » ne sont pas voisins), après retrait du plus long début et de la plus longue fin communs, le début commun faisant au moins 3 caractères (« Ant » et « Bat » ne sont pas voisins) (« Face A » / « Face B », « Disk 1 of 2 » / « Disk 2 of 2 », « jeu_a » / « jeu_b »). `next_side(noms, courant)` renvoie, parmi les voisins du courant (lui compris) triés sans la casse, celui qui le suit, en revenant au premier après le dernier ; aucun voisin → `None`. | `disk_sides` |

## Affichage (`ui.rs`)

| ID | Élément | Test |
|---|---|---|
| CD-UI-001 | Police : les 256 caractères 8 × 8 de la ROM de l'OS en &3800. Grille de texte de 48 colonnes × 35 lignes, chaque caractère faisant 16 × 8 pixels dans l'image 768 × 280 (pixels doublés en largeur, comme en mode 1). | `text_rendering` |
| CD-UI-002 | Menu : fenêtre bleu foncé à texte jaune, entrée choisie en vidéo inverse, titre en blanc ; l'image gelée reste visible autour, assombrie de moitié. | `menu_overlay` |
| CD-UI-004 | Message bref en marche : bandeau bleu à texte jaune en haut de l'image (ligne 1), affiché 100 trames (2 s) par-dessus l'image émulée, sans la modifier. | INT-012 |
| CD-UI-003 | Sortie 768 × 560 : chaque ligne doublée ; « scanlines » : la seconde ligne à 50 % ; moniteur vert : luminance (0,30 R + 0,59 G + 0,11 B) rendue en vert. | `output_filters` |

## Menus (`menu.rs`)

| ID | Élément | Test |
|---|---|---|
| CD-MNU-001 | Arborescence : Reprendre ; Machine (modèle, ROM, cartouche, ROMs d'extension, Multiface II, reset, mise sous tension ; le modèle, la ROM et la cartouche choisis prennent effet à la mise sous tension) ; Médias (disque A, disque B : insérer, éjecter, retourner ; cassette : insérer, touche PLAY, rembobiner, éjecter, avec l'état de la platine affiché : « Touche PLAY : enfoncée / relevée » (Entrée la bascule ; une cassette insérée a la touche enfoncée, le CPC pilote le moteur), « Moteur : en marche / arrêté », position « bloc n/N » ; le libellé montre toujours l'état, jamais l'action ; snapshot : charger, sauver) ; Clavier (agencement, mode, joystick au clavier) ; Vidéo (moniteur, scanlines, taille de la fenêtre ×1/×2, plein écran) ; Audio (volume, stéréo, son de la cassette) ; Système (sauver la configuration, quitter, raccourcis) ; Raccourcis (liste des touches F, CD-HOT-003). | `menu_tree` |
| CD-MNU-005 | Page « ROMs d'extension » (Machine) : une ligne par slot du modèle (0 à 7 sur le 464, 0 à 15 sur le 664 et le 6128) : « Slot n : fichier » (numéro sur deux colonnes), « Slot  0 : BASIC », « Slot  7 : AMSDOS » (défauts) ou « (vide) » ; puis « Mise sous tension » (les slots prennent effet à la mise sous tension) et Retour. Entrée sur un slot ouvre le navigateur des ROMs, dont la première ligne « (vider le slot) » rend le slot à son défaut. Sur un Plus : une ligne d'information « ROMs de la cartouche ». | `rom_slots_page` |
| CD-MNU-006 | Nouveau média : `Command::NewDisk(lecteur, chemin, format)` écrit une disquette vierge (CD-FMT-005) en EDSK puis l'insère ; `Command::NewTape(chemin)` écrit une cassette vierge (en-tête TZX seul) puis l'insère (PLAY sans effet tant qu'elle est vierge). Un fichier du même nom (casse ignorée) dans le dossier : refus, message « nom existe deja », rien n'est écrasé. | INT-022 |
| CD-MNU-002 | Navigation : haut/bas, Entrée ou droite pour activer, Échap ou gauche pour revenir, F12 pour reprendre de n'importe où ; manette : haut/bas, feu = Entrée. Un choix (modèle, agencement…) change de valeur avec Entrée, gauche et droite. | `navigation` |
| CD-MNU-003 | Navigateur de fichiers : dossier de départ selon le média (`sd:/rusty-cpc/disks`…), entrée `..`, dossiers entre crochets, défilement ; choisir un fichier produit la commande correspondante. | `file_picker` |
| CD-MNU-004 | Le menu est une machine à états : il lit un `Status` (configuration, médias insérés, état de la cassette, message) et les listes de fichiers du VFS, et produit des `Command` ; il ne touche jamais la machine. Les réglages produisent `Command::Config` avec la nouvelle configuration. | `commands_only` |

## Session (`session.rs`)

| ID | Élément | Test |
|---|---|---|
| CD-SES-001 | Construction de la machine depuis la configuration, via les systèmes de fichiers : ROM `sd:/rusty-cpc/roms/cpc<modèle>.rom` (ou la ROM configurée) et `sd:/rusty-cpc/roms/amsdos.rom` ; cartouche configurée (par défaut `sd:/rusty-cpc/cartridges/AmstradPlus.f4.cpr`) pour un Plus ; médias de la configuration. Une ROM ou une cartouche système manquante est une erreur rendue à l'hôte (sans ROM, pas de police pour le menu) ; un média manquant donne un message dans le menu, qui s'ouvre. | INT-009 |
| CD-SES-002 | `frame()` : lit les entrées ; F12 bascule la pause, toujours entre deux trames ; en marche, les touches vont au clavier (CD-KBD), la trame est émulée, le son est poussé (volume, mono ou stéréo) et l'image rendue ; en pause, rien n'est émulé ni joué, et le menu est dessiné sur l'image gelée. | INT-009 |
| CD-SES-003 | La pause n'altère pas l'émulation : une machine mise en pause puis relancée a le même état qu'une machine qui n'a pas été interrompue, au même nombre de trames émulées. | SYS-HYP-001 |
| CD-SES-004 | Un disque modifié est réécrit en EDSK dans son fichier quand il est éjecté, remplacé, à la mise sous tension et en quittant. | INT-009 |
| CD-SES-005 | « Sauver le snapshot » écrit `sd:/rusty-cpc/snapshots/snapNNN.sna` (premier numéro libre). | INT-009 |
| CD-SES-007 | ROMs d'extension (modèles classiques) : à la construction, chaque slot configuré reçoit sa ROM (en-tête AMSDOS retiré, CD-FMT-040 ; 16 Ko, complétée ou tronquée), après le BASIC (slot 0) et AMSDOS (slot 7, 664 et 6128). Un slot configuré remplace la ROM par défaut ; un slot vidé la rend. Un fichier illisible n'empêche pas le démarrage : le slot reste vide et le menu affiche un message. Le 464 ne prend que les slots 0 à 7 (son firmware ne cherche pas au-delà) ; les Plus ignorent les slots (ROMs de la cartouche). | INT-016, SYS-HYP-003 |
| CD-SES-008 | Retourner la disquette d'un lecteur (`Command::FlipDisk(lecteur)`) : liste du dossier (ou du dossier de l'archive) du fichier inséré, fichiers de disquette seulement, puis `next_side` (CD-VFS-006) ; la disquette en place est réécrite si elle a été modifiée (CD-SES-004), puis l'autre face est insérée dans le même lecteur, et le bandeau (ou le pied du menu) indique son nom. Lecteur vide : « Pas de disquette en A » ; aucune autre face : « Pas d'autre face pour <nom> ». Le menu Médias propose « Retourner A » et « Retourner B » après les entrées « Ejecter ». | INT-019 |
| CD-SES-009 | Son de la trame (`push_audio`) : réserve cible R = 60 ms dans la file de la plate-forme. Avant d'être poussés, les échantillons sont rééchantillonnés (interpolation linéaire, position fractionnaire conservée d'une trame à l'autre) avec un rapport 1 + 0,005 × (R − file) / R, borné à ±0,5 % : trop peu de son en réserve → un peu plus d'échantillons, et inversement (inaudible). Au-delà de 4 × R en file, le son de la trame est jeté. `Session::audio_low()` est vrai quand la machine tourne (ni pause, ni accélération F9) et que la file contient moins de R / 2 : l'hôte émule alors la trame suivante sans attendre (rattrapage au démarrage et après un trou). | `audio_rate_control`, INT-020 |
| CD-SES-010 | Cassette enregistrée (`Tape::is_modified`) : réécrite en CDT (CD-FMT-017) à son chemin (une archive ZIP est réécrite, CD-VFS-004) à l'éjection, à l'insertion d'une autre cassette, à la mise sous tension et à la fin de session ; à la fin de session elle reste insérée et l'enregistrement en cours continue. `Command::TapeRecord` enfonce REC et PLAY (CD-TAP-006) ; F4 relâche PLAY comme REC. | INT-022 |
| CD-SES-006 | « Quitter » renvoie `Action::Quit` ; l'hôte termine (PC) ou redémarre (Pi). La fermeture de la fenêtre arrive par `InputEvent::Quit`. | INT-009 |

## Raccourcis (`session.rs`)

Inspirés de Caprice32 (F1 aide ou menu, F2 plein écran, F3 capture, F4 PLAY, F5 reset), avec le reset à deux
touches comme CPCEC, pour éviter les fausses manœuvres.

| ID | Élément | Test |
|---|---|---|
| CD-HOT-001 | F1 à F12 (usages HID 0x3A à 0x45) sont réservées à l'hyperviseur : elles n'atteignent jamais la matrice du CPC, ni à l'appui ni au relâcher. Elles agissent en marche comme en pause (sauf F9). La session suit elle-même l'état des touches Maj de l'hôte (0xE1, 0xE5), en marche comme en pause. | INT-015 |
| CD-HOT-002 | Retour : chaque raccourci affiche un bandeau de 2 s en marche (CD-UI-004) ; en pause, le même texte va au pied du menu. | INT-015 |
| CD-HOT-003 | F1 : met en pause et ouvre la page « Raccourcis » du menu (liste des touches, lignes d'information). La page est aussi accessible depuis Système. | INT-015, `help_page` |
| CD-HOT-004 | F2 : bascule le plein écran (réglage `fullscreen`, `set_display`, enregistré par CD-CFG-003). | INT-015 |
| CD-HOT-005 | F3 : capture de l'image telle qu'affichée (768 × 560, moniteur et scanlines appliqués ; sans menu ni bandeau ; en pause, l'image gelée) dans `sd:/rusty-cpc/screenshots/ecranNNN.png` (premier numéro libre). PNG RGB 8 bits, compressé (zlib, `miniz_oxide`, sans `std`). | INT-015, `png_round_trip` |
| CD-HOT-006 | F4 : bascule la touche PLAY de la cassette (comme le menu Médias) ; sans cassette, le bandeau le dit. | INT-015 |
| CD-HOT-007 | Maj+F5 : reset du CPC (comme le menu Machine), puis reprise. F5 seule ne fait qu'afficher « Reset : Maj+F5 ». | INT-015 |
| CD-HOT-008 | F6 : snapshot rapide dans `sd:/rusty-cpc/snapshots/rapide.sna` (écrasé à chaque fois). F7 : le recharge et reprend ; absent, le bandeau le dit. | INT-015 |
| CD-HOT-009 | F8 : bascule le joystick au clavier (CD-KBD-006 : flèches, Ctrl droit, Maj droite), enregistré par CD-CFG-003 ; toutes les touches sont relâchées. | INT-015 |
| CD-HOT-010 | F9 maintenue, en marche : chaque appel de `frame()` émule 5 trames ; seule la dernière image est affichée, le son est coupé (la cassette avance aussi 5 fois plus vite). F9 relâchée, ou la pause, rend la vitesse normale. | INT-015 |
| CD-HOT-011 | F10 : met en pause et ouvre le menu sur la page Médias. | INT-015 |
| CD-HOT-012 | Maj+F12 : bouton STOP du Multiface II (CD-MF2-011). | INT-017 |
| CD-HOT-013 | Maj+F10 : retourner la disquette A (CD-SES-008), sans ouvrir le menu ; F10 seule garde son rôle. | INT-019 |

## Tests d'intégration et système

| ID | Description |
|---|---|
| INT-009 | Session + machine + plate-forme factice (entrées scriptées, système de fichiers en mémoire) : F12 gèle la machine ; le menu Médias → Disque A → fichier insère le disque ; F12 relance ; un disque modifié est réécrit à l'éjection ; un snapshot est sauvé ; « Quitter » renvoie `Quit`. |
| INT-011 | Agencement `auto` : une plate-forme qui annonce `fr` donne, en mode symbolique avec la ROM anglaise, `;` et `.` sur les touches AZERTY correspondantes ; le menu affiche « auto (fr) ». |
| INT-012 | F11 bascule le mode clavier et affiche le bandeau ; `config.ini` est écrit sans passer par le menu et relu au démarrage suivant ; enregistrement coupé : rien n'est écrit. Défaut : symbolique. |
| INT-013 | Menu Vidéo : taille ×2 puis plein écran → la plate-forme reçoit `set_display(2, false)` puis `set_display(2, true)` ; au démarrage, la configuration enregistrée est appliquée. |
| INT-014 | 464 avec une cassette, moteur en marche : le son contient la bande ; option coupée, ou 6128 : silence. |
| INT-010 | Configuration sauvée par le menu Système puis relue au démarrage d'une nouvelle session. |
| INT-016 | ROMs d'extension sur la plate-forme factice : une ROM placée dans le slot 5 par le menu est visible en &C000 quand le slot 5 est choisi, après la mise sous tension ; un slot vidé redevient vide ; un fichier absent donne un message ; la configuration garde le slot ; une ROM précédée d'un en-tête AMSDOS est chargée sans lui (CD-FMT-040). |
| INT-018 | Archives ZIP sur la plate-forme factice : une disquette et une cassette dans des archives sont insérées par le navigateur (l'archive s'ouvre comme un dossier) ; la disquette modifiée puis éjectée est réécrite dans l'archive, dont l'autre entrée reste intacte. |
| INT-019 | Faces d'un jeu sur la plate-forme factice : une archive contenant « Face A » et « Face B » ; Maj+F10 passe de A à B puis revient à A, la face modifiée étant réécrite dans l'archive ; « Retourner B » du menu Médias sur un lecteur vide affiche le message ; une disquette sans voisine aussi. |
| INT-020 | Son sur la plate-forme factice (file qui se vide à 44,1 kHz selon l'horloge simulée) : file vide → `audio_low` vrai et rattrapage ; en régime, la file reste près de 60 ms ; avec une carte son 0,3 % plus lente que l'horloge de l'hôte pendant 1 minute simulée, la file reste entre 30 et 120 ms (après 10 s de mise en place) sans son jeté ; en pause, `audio_low` reste faux. |
| INT-015 | Raccourcis F1 à F10 sur la session et la plate-forme factice : F1 et F10 ouvrent les pages Raccourcis et Médias ; F2 demande le plein écran ; F3 écrit un PNG 768 × 560 lisible ; F4 bascule PLAY ; F5 seule ne fait rien, Maj+F5 remet le PC à 0 ; F6 puis F7 restaurent la RAM ; F8 bascule le joystick au clavier ; F9 maintenue émule 5 trames par appel ; aucune touche F n'atteint la matrice du CPC. |
| INT-022 | Nouveau média et enregistrement : disquette SYSTEM créée et insérée en B ; nom existant refusé ; cassette vierge créée et insérée ; REC, niveaux écrits par le CPC (simulés), F4, éjection : le CDT relu a un bloc de deux impulsions ; réinsérée, réenregistrée depuis le début puis fin de session : sauvée, enregistrement toujours en cours. |
| SYS-HYP-001 | 6128 avec les ROMs réelles : 300 trames avec une pause au milieu donnent la même mémoire et les mêmes registres que 300 trames sans pause. |
| SYS-HYP-003 | 6128 avec les ROMs réelles et une ROM d'arrière-plan de test (en-tête, table des noms, initialisation qui écrit un message par TXT OUTPUT) dans le slot 5 : le message apparaît au démarrage. Sur le 464, la même ROM dans le slot 9 est ignorée, et vue dans le slot 5. |
| SYS-HYP-002 | Mode symbolique, hôte AZERTY, ROM anglaise : les touches hôte de « print 2+2 » (positions AZERTY) affichent 4. Même chose avec la ROM française en mode symbolique depuis un hôte QWERTY. Ponctuation AZERTY `" ; . : ! ? ,` tapée telle quelle. |

## Frontal PC (`hosts/desktop`)

| ID | Élément | Vérification |
|---|---|---|
| CD-DSK-011 | Le frontal implémente `Platform` (vidéo 768 × 560, file audio SDL, entrées SDL converties en usages HID, horloge) et appelle `Session::frame()` à 50 Hz ; il ne contient plus de logique d'émulation. | Test de fumée |
| CD-DSK-012 | Les options de la ligne de commande (CD-DSK-001 à 010) remplacent la configuration au démarrage, sans la modifier sur disque. Le frontal n'intercepte aucune touche F : F1 à F12 sont les raccourcis de l'hyperviseur (CD-HOT). Avec une option de ligne de commande (modèle, ROM, cartouche, médias, snapshot, `--frames`), l'enregistrement automatique de la configuration est coupé (CD-CFG-003). | Test de fumée |
