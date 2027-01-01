# 02 — Spécification système

Comportements observables du système, vérifiés par les tests système (SYS-*).

## Machines (SP-MAC)

| ID | Spécification | Exigence | Test |
|---|---|---|---|
| SP-MAC-001 | Les ROMs de 32 Ko (`cpc464.rom`, `cpc664.rom`, `cpc6128.rom`) contiennent l'OS en 0-16 Ko (ROM basse) et le BASIC en 16-32 Ko (ROM haute 0). | EX-EMU-001 | SYS-MAC-001 |
| SP-MAC-002 | Le 664 et le 6128 placent `amsdos.rom` en ROM haute 7. | EX-EMU-001 | SYS-MAC-002 |
| SP-MAC-003 | Après un reset, chaque modèle affiche son message de démarrage, puis `Ready`, en moins de 2 s émulées. | EX-EMU-001 | SYS-MAC-003 |
| SP-MAC-004 | Le CRTC est de type 0 ou 1 par défaut sur 464, 664 et 6128 (configurable), et de type 3 sur les Plus. | EX-EMU-004 | SYS-MAC-004 |
| SP-MAC-005 | Le 6128 gère les configurations de banking C0 à C7 par le port 7Fxx, avec les bits 7-6 à 11. | EX-EMU-001 | SYS-MAC-005 |
| SP-MAC-007 | Les ROMs nationales du 6128 (française, espagnole, suédoise…) se substituent à la ROM anglaise sans autre changement. | EX-EMU-001 | SYS-MAC-006 |
| SP-MAC-006 | Le 464+ et le 6128+ démarrent depuis la cartouche système `.cpr` (bancs de 16 Ko). | EX-EMU-002 | SYS-MAC-006 |

## Synchronisation (SP-TIM)

| ID | Spécification | Exigence | Test |
|---|---|---|---|
| SP-TIM-001 | Horloge CPU à 4 MHz ; une trame vidéo dure 19 968 µs (312 lignes de 64 µs). | EX-EMU-004 | SYS-TIM-001 |
| SP-TIM-002 | Les durées d'instructions suivent la table des NOP du CPC, avec l'alignement /WAIT du Gate Array. | EX-EMU-003, EX-EMU-004 | TU z80 (CD-Z80-010) |
| SP-TIM-003 | Le Gate Array émet une interruption toutes les 52 lignes HSYNC (6 par trame), resynchronisée par la VSYNC. | EX-EMU-004 | SYS-TIM-003 |
| SP-TIM-004 | Les écritures E/S sont datées au µs près, et l'effet d'un changement de palette en cours de ligne est visible au caractère près. | EX-EMU-004 | SYS-TIM-004 |
| SP-TIM-005 | Le moniteur suit la synchronisation horizontale comme un vrai moniteur, avec inertie : un déplacement de la HSYNC décale l'image progressivement, ce qui rend les modes entrelacés horizontalement (« Mode R » de la démo Batman Forever). | EX-EMU-004 | SYS-VID-001 |

## Vidéo (SP-VID)

| ID | Spécification | Exigence | Test |
|---|---|---|---|
| SP-VID-001 | Le framebuffer émulé fait 768 × 288 pixels (bordure comprise), en mode 2 à pleine résolution horizontale, et la sortie est doublée verticalement. | EX-PLT-004 | SYS-VID-001 |
| SP-VID-002 | Les modes 0, 1 et 2 (160, 320 et 640 pixels utiles) utilisent la palette de 27 couleurs matérielles. | EX-EMU-001 | SYS-VID-002 |

## Audio (SP-AUD)

| ID | Spécification | Exigence | Test |
|---|---|---|---|
| SP-AUD-001 | Le PSG est cadencé à 1 MHz et rééchantillonné vers la fréquence de l'hôte, avec un filtre passe-bas. | EX-EMU-008 | SYS-AUD-001 |
| SP-AUD-002 | Sur tous les modèles, la lecture et l'écriture de la cassette s'entendent faiblement : sur le 464 et le 464 Plus dans le haut-parleur, comme sur la machine réelle (diaphonie dans la platine intégrée, manuel de service CPC464 1985, p. 8 ; broche SOUND du connecteur de la platine du 464 Plus, manuel de service des Plus, p. 8) ; sur le 664, le 6128 et le 6128 Plus, c'est le haut-parleur du lecteur externe qu'on entend, rendu au même endroit (demande de l'utilisateur, décembre 2026). L'utilisateur peut couper ce son. | EX-EMU-006 | INT-014 |
| SP-AUD-003 | Le son est continu : la sortie garde environ 60 ms d'avance, sans trou ni saut, y compris quand l'ordinateur hôte est chargé ; l'écart entre l'horloge de l'hôte et celle de la carte son est compensé sans que cela s'entende. | EX-EMU-008 | INT-020, SYS-AUD-002 |

## Entrées (SP-INP)

| ID | Spécification | Exigence | Test |
|---|---|---|---|
| SP-INP-001 | La matrice clavier fait 10 lignes × 8 bits ; elle est lue par le PSG (port A), et la ligne est choisie par le PPI (port C, bits 0-3). | EX-PLT-006 | SYS-INP-001 |
| SP-INP-002 | Le joystick 0 est sur la ligne 9 et le joystick 1 sur la ligne 6. | EX-PLT-006 | SYS-INP-002 |
| SP-INP-003 | Une touche du clavier arrive à la machine émulée à l'instant de la trame où elle a été pressée ; manettes et joystick au clavier sont appliqués sans attendre. | EX-PLT-006, EX-EMU-004 | INT-028 |

## Plus (SP-PLS)

| ID | Spécification | Exigence | Test |
|---|---|---|---|
| SP-PLS-001 | Le 464+ et le 6128+ prennent toutes leurs ROMs (OS, BASIC, AMSDOS) dans la cartouche CPR insérée ; la cartouche système affiche son menu au démarrage, puis donne accès au BASIC. | EX-EMU-002 | SYS-PLS-001, SYS-PLS-002 |
| SP-PLS-002 | L'ASIC se déverrouille par la séquence officielle sur le port &BCxx ; ses registres apparaissent alors en &4000-&7FFF via RMR2. | EX-EMU-002 | INT-007 |
| SP-PLS-003 | Palette de 4096 couleurs, 16 sprites matériels 16 × 16, écran partagé et défilement fin. | EX-EMU-002 | INT-008 |
| SP-PLS-004 | Interruption raster programmable (vecteur IM2 réglable) et 3 canaux DMA vers le PSG. | EX-EMU-002 | INT-007, TU `dma_program` |

## Médias (SP-MED)

| ID | Spécification | Exigence | Test |
|---|---|---|---|
| SP-MED-001 | Le 664 et le 6128 lisent et écrivent les disquettes DSK et EDSK via AMSDOS (µPD765A en &FA7E/&FB7E/&FB7F, 2 lecteurs). Un disque modifié peut être réenregistré en EDSK. | EX-EMU-005 | SYS-MED-001 |
| SP-MED-002 | Les cassettes CDT/TZX sont lues à vitesse réelle, pilotées par le moteur (PPI port C bit 4), et le signal est lu sur le PPI port B bit 7. Les chargeurs rapides protégés (Speedlock) se chargent aussi. Le CPC enregistre sur une cassette (REC + PLAY), sauvegardée en CDT. | EX-EMU-006 | SYS-MED-002, SYS-MED-005, SYS-MED-006 |
| SP-MED-003 | Les snapshots SNA v1 à v3 se chargent ; la sauvegarde se fait en v2 (registres, puces, 64 ou 128 Ko de RAM). | EX-EMU-007 | SYS-MED-003 |

## Extensions (SP-EXT)

Conception : [04-conception/multiface.md](04-conception/multiface.md).

| ID | Spécification | Exigence | Test |
|---|---|---|---|
| SP-EXT-001 | Le Multiface II se branche sur un 464, un 664 ou un 6128 (ROM du boîtier fournie par l'utilisateur, choisie dans le menu Machine). Maj+F12 appuie sur son bouton STOP : le programme est figé et le menu du boîtier s'affiche ; le retour rend la main au programme, qui ne peut plus détecter le boîtier. | EX-EMU-010 | INT-017, SYS-MF2-001 |

## Hyperviseur (SP-HYP)

Conception : [04-conception/hyperviseur.md](04-conception/hyperviseur.md).

| ID | Spécification | Exigence | Test |
|---|---|---|---|
| SP-HYP-001 | F12 met l'émulation en pause entre deux trames et ouvre un menu dessiné par-dessus l'image gelée ; F12 ou « Reprendre » relance l'émulation sans en altérer l'état. | EX-HYP-001 | INT-009, SYS-HYP-001 |
| SP-HYP-002 | Le menu Machine choisit le modèle (464, 664, 6128, 464+, 6128+), la ROM de l'OS et la cartouche ; il propose le reset et la remise sous tension. Il place des ROMs d'extension dans les slots, comme les cartes d'extension de l'époque : slots 0 à 7 sur le 464, 0 à 15 sur le 664 et le 6128 (slot 0 : BASIC par défaut, slot 7 : AMSDOS par défaut). | EX-HYP-002 | INT-009, INT-016, SYS-HYP-003 |
| SP-HYP-003 | Le menu Médias insère et éjecte les disquettes A: et B:, la cassette (avec lecture, arrêt et rembobinage) et charge ou sauve un snapshot, par un navigateur de fichiers. Un disque modifié est réécrit à l'éjection. « Retourner A » (ou B) remplace la disquette par l'autre face du même jeu (fichier voisin du même dossier ou de la même archive : face A ↔ face B, disque 1 → disque 2 → disque 1). | EX-HYP-003 | INT-009, INT-019 |
| SP-HYP-004 | Le menu Clavier et manettes choisit l'agencement de l'hôte (QWERTY US, QWERTY UK, AZERTY FR, QWERTZ DE), le mode positionnel ou symbolique, et le joystick au clavier. En mode symbolique, les tables de traduction du clavier lues dans la ROM du CPC donnent la touche CPC du caractère tapé. | EX-HYP-004 | SYS-HYP-002 |
| SP-HYP-005 | Le menu Vidéo choisit le moniteur couleur ou vert et les scanlines ; le menu Audio règle le volume et la stéréo. | EX-HYP-005 | TU `output_filters` |
| SP-HYP-006 | La configuration est enregistrée dans `sd:/rusty-cpc/config.ini` (sur PC : dossier de configuration de l'utilisateur, SP-APP-001) et rechargée au démarrage. | EX-HYP-006 | INT-010 |
| SP-HYP-007 | Raccourcis : F1 aide, F2 plein écran, F3 capture d'écran PNG, F4 touche PLAY, Maj+F5 reset, F6/F7 sauver/charger le snapshot rapide, F8 joystick au clavier, F9 maintenue accélère, F10 menu Médias, Maj+F10 retourner la disquette A, F11 mode clavier, F12 menu. Chaque action est confirmée par un bandeau. Les touches F du PC ne vont plus au CPC (ses touches f0-f9 restent sur le pavé numérique). | EX-HYP-007 | INT-015 |
| SP-HYP-008 | Le navigateur de fichiers présente chaque archive `.zip` comme un dossier : on y entre et on y choisit un média du type demandé. Une disquette modifiée prise dans une archive est réécrite dans l'archive. En ligne de commande, une archive passée à `--disk`, `--tape`, `--sna`, `--cart` ou `--rom` charge son premier média du bon type. Archives prises en charge : méthodes « stockée » et « deflate », sans chiffrement ni ZIP64. | EX-HYP-008 | INT-018 |
| SP-HYP-009 | Manettes : la croix et le stick gauche donnent les directions du joystick ; A et X le tir 1 ; B et Y le tir 2 ; Start (ou Home) ouvre et ferme le menu, où la croix choisit, A valide et B revient ; Select appuie sur la touche Espace du CPC. La première manette branchée est le joystick 1, la deuxième le joystick 2, les suivantes sont ignorées ; débranchée, une manette relâche tout. La page Clavier du menu affiche le nom de la manette de chaque joystick et propose « Echanger les joysticks » (enregistré dans `config.ini`). | EX-HYP-009 | INT-024, REC-HYP-011 |

## Débogage (SP-DBG)

Conception : [04-conception/debogage.md](04-conception/debogage.md).

| ID | Spécification | Exigence | Test |
|---|---|---|---|
| SP-DBG-001 | `rusty-cpc --gdb PORT` ouvre un serveur au protocole GDB (Remote Serial Protocol) sur 127.0.0.1, pour un client à la fois. Sans l'option, aucun port n'est ouvert. | EX-DBG-003 | INT-032 |
| SP-DBG-002 | Registres AF, BC, DE, HL, SP, PC, IX, IY, AF', BC', DE', HL' et IR, en lecture et en écriture, décrits comme dans GDB. | EX-DBG-001 | INT-031 |
| SP-DBG-003 | Mémoire en lecture et en écriture : vue du CPU (&00000 à &0FFFF) et RAM physique à plat (à partir de &10000). | EX-DBG-001 | INT-031 |
| SP-DBG-004 | Arrêt, reprise, pas à pas, points d'arrêt en RAM et en ROM, surveillance des lectures et des écritures. | EX-DBG-002 | INT-031 |
| SP-DBG-005 | La connexion arrête le CPC ; la déconnexion, même brutale, efface les points d'arrêt et le relance. | EX-DBG-002 | INT-031, INT-032 |
| SP-DBG-006 | Pictogramme animé en haut à droite de l'image : deux barres ambre quand le CPC est arrêté, carré rouge quand le programme débogué est terminé, triangle vert pendant le débogage en marche. Aucun sans client, ni pour un client qui ne fait qu'observer un programme en marche. | EX-DBG-004 | INT-033 |
| SP-DBG-007 | À l'arrêt, l'image est entière et montre tout ce que le programme a déjà écrit à l'écran. | EX-DBG-004 | INT-034 |
| SP-DBG-008 | Le menu F12 (Système, Débogage) ouvre et arrête le serveur sans relancer l'application, change son port et montre si un client est connecté. Le serveur reste éteint au démarrage ; seul le port est enregistré. | EX-DBG-002, EX-DBG-003 | INT-035 |

## Application PC (SP-APP)

Conception : [04-conception/clavier-desktop.md](04-conception/clavier-desktop.md) (CD-DSK) et
[04-conception/distribution.md](04-conception/distribution.md) (CD-PKG).

| ID | Spécification | Exigence | Test |
|---|---|---|---|
| SP-APP-001 | Emplacements sur PC (l'adresse `sd:/rusty-cpc/…` reste la même pour l'hyperviseur) : `config.ini` dans le dossier de configuration de l'utilisateur (Linux `$XDG_CONFIG_HOME/rusty-cpc`, par défaut `~/.config/rusty-cpc` ; Windows `%APPDATA%\Rusty CPC` ; macOS `~/Library/Application Support/Rusty CPC`) ; `roms/`, `disks/`, `tapes/`, `cartridges/`, `snapshots/` et `screenshots/` dans `Rusty CPC` des Documents de l'utilisateur (Linux `$XDG_DOCUMENTS_DIR`, à défaut le dossier de données), où l'utilisateur dépose ses ROMs sans chercher un dossier caché. Si l'ancien dossier des ROMs de la version 0.1.0 (dossier de données : Linux `~/.local/share/rusty-cpc/roms`, Windows `%APPDATA%\Rusty CPC\roms`, macOS `~/Library/Application Support/Rusty CPC/roms`) contient déjà des ROMs, il reste utilisé. | EX-APP-003 | TU `paths::*`, REC-APP-003 |
| SP-APP-002 | Ordre de choix des emplacements : `--media DIR`, puis la variable `RUSTY_CPC_MEDIA` (tout dans ce dossier, comme la carte SD du Pi) ; sinon un dossier `media/` à côté de l'exécutable (version portable) ; sinon un dossier `media/roms/` dans le dossier courant (lancement depuis le dépôt) ; sinon les emplacements de SP-APP-001. | EX-APP-002, EX-APP-003 | TU `paths::*` |
| SP-APP-003 | Au lancement, l'écran d'accueil (logo) s'affiche environ 1,5 s, ou jusqu'à une touche. Premier lancement : les dossiers manquants sont créés, et les notices `roms/LISEZMOI.txt`, `README.txt` et `LEEME.txt` (français, anglais, espagnol) décrivent les ROMs incluses et les noms qui les remplacent. Une erreur qui empêche de démarrer (ROM ou cartouche choisie absente, option invalide) s'affiche dans une fenêtre de message, avec le chemin réel du dossier `roms/` et la notice dans la langue des menus. | EX-APP-002 | TU `first_run`, REC-APP-003 |
| SP-APP-004 | Ouverture d'un média : un fichier donné sans option sur la ligne de commande (`rusty-cpc jeu.dsk`) ou déposé sur la fenêtre est reconnu par son extension : `.dsk` en A:, `.cdt`/`.tzx` en cassette, `.sna` restauré, `.cpr` branché (le modèle passe en 6128+ s'il n'est pas un Plus), `.zip` selon le premier média qu'il contient (disquette, puis cassette, snapshot, cartouche). Les associations de fichiers des installateurs lancent l'application de cette façon. | EX-APP-004 | TU `media_kind`, REC-APP-004 |
| SP-APP-005 | Paquets : Windows, programme d'installation (par utilisateur par défaut, raccourci, associations de fichiers en option, désinstallation) et archive portable ; macOS, image disque contenant `Rusty CPC.app` (Intel et Apple Silicon) ; Linux, `.deb` (amd64, arm64) et AppImage (x86_64, aarch64) avec lanceur, icône et types de fichiers ; Arch Linux, `rusty-cpc` (compilé) et `rusty-cpc-bin` (binaire) sur l'AUR. Aucun paquet ne contient de ROM (EX-CTR-002). | EX-APP-001 | REC-APP-001, REC-APP-002 |
| SP-APP-006 | Un tag `v<version>` poussé sur GitHub produit tous les paquets, leurs sommes SHA-256 et une version brouillon de la page des versions, publiée à la main ; à sa publication, les paquets AUR sont mis à jour si la clé d'accès est configurée. Les tests tournent sous Linux, Windows et macOS à chaque envoi. | EX-APP-005 | REC-APP-005 |
| SP-APP-007 | ROMs système incluses dans l'exécutable, sur PC comme sur Pi : 464, 664 et 6128 anglais, 6128 français et espagnol, AMSDOS, cartouche système des Plus anglaise et française. Langue : réglage `language` (menu Machine), par défaut celle du clavier (français pour un clavier français, anglais sinon) ; une langue absente pour le modèle donne la ROM anglaise, avec un bandeau. Une ROM déposée dans `roms/` (ou `cartridges/`) sous le nom attendu passe avant celle incluse. La ROM chargée est reconnue par sa taille et son CRC-32 (menu Machine, ligne Version) ; un fichier au nom d'une ROM connue mais au contenu différent est signalé par un bandeau, sans arrêter la machine. La mention des droits d'Amstrad figure sous les raccourcis (F1) et dans `THIRD-PARTY.md`. | EX-APP-006 | INT-025, REC-APP-006 |
| SP-APP-008 | Langue des menus (menus, bandeaux, messages, aides, page F1, descriptions des ROMs) : français, anglais ou espagnol. Réglage « Langue des menus » en tête de la page Système, enregistré dans `[interface] language` (auto, fr, en, es). En `auto` : la langue préférée du système (PC : celle que donne SDL ; une autre langue donne l'anglais), sinon, quand l'hôte ne la donne pas (Pi), français pour un clavier AZERTY FR et anglais pour un autre. Le changement est immédiat, sans mise sous tension. Indépendante de la langue des ROMs du CPC (SP-APP-007). Les erreurs de fichier et de format disent leur cause en clair (« fichier absent », « fichier tronqué »…). L'aide de la ligne de commande, ses erreurs, les fenêtres d'erreur au démarrage (avec la notice des ROMs), l'écran d'erreur du Pi et le titre de la fenêtre suivent la même langue : avant la session, celle de `config.ini` si elle est lisible, sinon celle du système. | EX-APP-007 | INT-026, `every_page_translated`, `errors_explained`, `early_language`, REC-APP-007 |
| SP-APP-009 | La cassette de démonstration « Welcome to Amsoft » (Amsoft 1984, livrée avec les 464 ; faces A et B) est incluse, sans modification, avec l'autorisation d'Amstrad (mentionnée dans `THIRD-PARTY.md`). Elle est déposée dans `tapes/` quand ce dossier est créé (premier lancement, version portable) et sur la partition du Pi ; effacée, elle ne revient pas. Elle se charge en entier sur 464. | EX-APP-008 | SYS-MED-007, `demos_are_the_originals`, `first_run_creates_folders`, REC-APP-008 |
| SP-APP-010 | PC : la page Médias du menu montre le dossier des médias (chemin abrégé par `~` sous Linux et macOS) et propose « Ouvrir le dossier », qui l'ouvre dans le gestionnaire de fichiers du système (Explorateur, Finder, `xdg-open`) ; un échec est signalé. Le navigateur de fichiers propose, depuis le dossier du type de média, le dossier personnel et le dossier Téléchargements de l'hôte, et de là un retour au dossier des médias. Sur le Pi (dossiers non accessibles depuis un autre système), ces lignes n'existent pas. | EX-APP-009 | INT-027, `media_folder_lines`, `picker_places`, REC-APP-009 |

## Raspberry Pi (SP-PI)

Conception : [04-conception/pi-linux.md](04-conception/pi-linux.md) (CD-PI).

| ID | Spécification | Exigence | Test |
|---|---|---|---|
| SP-PI-001 | Une seule image `rusty-cpc-<version>-pi.img.xz` démarre le Pi 4 et le Pi 5. Elle a trois partitions : `boot` (FAT32 : firmware, noyau, arbres de périphériques, `config.txt`, `cmdline.txt`), le système en lecture seule (squashfs) et `RUSTYCPC` (FAT32). | EX-PLT-001, EX-PLT-002 | REC-PLT-001, REC-PLT-002 |
| SP-PI-002 | `RUSTYCPC` est le dossier `sd:/rusty-cpc/` de l'hyperviseur : `roms/`, `disks/`, `tapes/`, `cartridges/`, `snapshots/`, `screenshots/`, `config.ini`, et `wifi.txt` (réseau Wi-Fi et mot de passe). Au premier démarrage, elle s'agrandit pour occuper toute la carte, ses dossiers sont créés et les notices de `roms/` (`LISEZMOI.txt`, `README.txt`, `LEEME.txt`) listent les ROMs attendues (comme sur PC, SP-APP-003). | EX-PLT-007 | REC-PLT-002, REC-PLT-007 |
| SP-PI-003 | Le noyau lance directement `rusty-init` (PID 1), qui monte `RUSTYCPC` puis lance l'émulateur sans attendre le réseau ; l'écran BASIC (ou le menu de la cartouche) apparaît en 3 s au plus après la mise sous tension, 2 s visées. Aucun message du firmware ni du noyau ne s'affiche. | EX-PLT-001, EX-PLT-003 | REC-PLT-003 |
| SP-PI-004 | La sortie HDMI passe en 50 Hz (720p50, sinon 1080p50, sinon 576p50) ; l'image est présentée une fois par trame, synchronisée sur le balayage de l'écran. Sans mode à 50 Hz, l'écran garde son mode préféré et la cadence suit l'horloge, comme sur PC ; le bandeau le signale au démarrage. | EX-PLT-004 | REC-PLT-004 |
| SP-PI-005 | Le son sort à 48 kHz sur l'HDMI, ou sur le jack du Pi 4 si `[audio] output=jack` ; la réserve et la compensation de dérive sont celles du PC (SP-AUD-003). | EX-PLT-005 | REC-PLT-005 |
| SP-PI-006 | Les claviers et manettes USB sont reconnus à chaud. Les touches ont les mêmes codes positionnels que sur PC (usage HID), donc les mêmes agencements, raccourcis et menus (SP-HYP-004, SP-HYP-007). | EX-PLT-006 | REC-PLT-006 |
| SP-PI-007 | Chaque fichier écrit sur `RUSTYCPC` (disquette, snapshot, configuration, capture) est écrit dans un fichier temporaire, vidé sur la carte (`fsync`), puis renommé : une coupure de courant laisse l'ancienne ou la nouvelle version. Le système, en lecture seule, n'est jamais modifié. | EX-PLT-007 | REC-PLT-007 |
| SP-PI-008 | Sur Pi, l'entrée « Quitter » du menu devient « Éteindre » et « Redémarrer » : les médias modifiés sont réécrits, la carte est vidée, puis le Pi s'éteint ou redémarre. | EX-PLT-008 | REC-PLT-008 |
| SP-PI-009 | Si `wifi.txt` existe, le Pi se connecte au Wi-Fi en arrière-plan ; Ethernet et Wi-Fi obtiennent leur adresse par DHCP. Le réseau ne retarde pas le démarrage. | EX-NET-004, EX-NET-005 | REC-NET-004 |
| SP-PI-010 | Une erreur qui empêche de démarrer (ROM choisie absente…) s'affiche à l'écran, avec la notice de `roms/` dans la langue des menus ; une touche éteint le Pi. | EX-PLT-007 | REC-PLT-002 |

_Les sections boîtier (SP-BOX) et réseau et fichiers (SP-NET) seront détaillées au démarrage des phases 9 et 10._
