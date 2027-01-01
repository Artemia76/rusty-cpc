# 01 — Exigences (besoin utilisateur)

Priorité : **M** (obligatoire), **S** (souhaitable), **C** (confort).

## Plate-forme (EX-PLT)

| ID | Exigence | Prio | Recette |
|---|---|---|---|
| EX-PLT-001 | Le système démarre sur un Raspberry Pi 4 ou un Raspberry Pi 5 (64 bits) depuis une carte SD, directement sur l'émulateur : un Linux minimal sans bureau, invisible pour l'utilisateur, lance l'émulateur en plein écran comme seul programme. | M | REC-PLT-001 |
| EX-PLT-002 | Le système est installable par simple écriture d'une image sur carte SD (dd, Raspberry Pi Imager). La même image sert pour le Pi 4 et le Pi 5. | M | REC-PLT-002 |
| EX-PLT-003 | Comme sur le CPC d'origine, l'écran BASIC (ou le menu de la cartouche sur les Plus) apparaît en 3 s au plus après la mise sous tension ; l'objectif est 2 s. | M | REC-PLT-003 |
| EX-PLT-004 | La sortie vidéo est en HDMI à 50 Hz, et l'image reste fluide, sans déchirure. | M | REC-PLT-004 |
| EX-PLT-005 | Le son sort par HDMI, ou par le jack 3,5 mm sur le Pi 4, sans craquement. | M | REC-PLT-005 |
| EX-PLT-006 | Un clavier USB (y compris un clavier mécanique programmable) et une manette USB (EX-HYP-009) sont pris en charge. | M | REC-PLT-006 |
| EX-PLT-007 | Les médias (ROMs, disquettes, cassettes, cartouches, snapshots) et la configuration sont sur une partition de la carte SD lisible et modifiable depuis n'importe quel PC (FAT32). Une coupure de courant n'abîme ni le système ni cette partition au-delà du fichier en cours d'écriture. | M | REC-PLT-007 |
| EX-PLT-008 | Le menu propose d'éteindre et de redémarrer le Pi proprement. | M | REC-PLT-008 |

## Boîtier (EX-BOX, phase 9)

| ID | Exigence | Prio | Recette |
|---|---|---|---|
| EX-BOX-001 | Un vrai clavier de CPC, ou un clavier mécanique câblé comme lui (matrice 10 × 8), se branche sur le GPIO du Pi. | S | REC-BOX-001 |
| EX-BOX-002 | Des boutons sur le GPIO éteignent proprement le Pi et font un reset du CPC. | S | REC-BOX-002 |
| EX-BOX-003 | Des voyants sur le GPIO montrent l'alimentation, l'activité de la disquette et le moteur de la cassette. | C | REC-BOX-003 |
| EX-BOX-004 | Un joystick d'époque (prise DB9) se branche sur le GPIO. | C | REC-BOX-004 |

## Application PC (EX-APP)

| ID | Exigence | Prio | Recette |
|---|---|---|---|
| EX-APP-001 | L'émulateur est livré comme application PC simple pour Linux, Windows et macOS, avec les mêmes menus et la même configuration que sur le Pi. Chaque système a son installateur : programme d'installation sous Windows, image disque sous macOS, paquet `.deb` et AppImage sous Linux, paquet construit et installé localement par un script sous Arch Linux. | M | REC-APP-001 |
| EX-APP-002 | L'application s'installe sans compilation (binaire ou paquet) et trouve ses médias dans un dossier configurable. | M | REC-APP-002 |
| EX-APP-003 | Une fois installée, l'application range ses fichiers aux emplacements prévus par chaque système (configuration, données, documents de l'utilisateur) ; les médias de l'utilisateur sont dans un dossier visible de ses Documents. Une version portable garde tout à côté de l'exécutable. | M | REC-APP-003 |
| EX-APP-004 | Un média (disquette, cassette, snapshot, cartouche, archive ZIP) s'ouvre par double-clic dans le gestionnaire de fichiers ou par glisser-déposer sur la fenêtre. | S | REC-APP-004 |
| EX-APP-005 | Les installateurs de chaque version sont produits automatiquement, à partir du dépôt, sans intervention manuelle. | S | REC-APP-005 |
| EX-APP-006 | Les ROMs système du CPC sont livrées avec l'application (avec l'autorisation d'Amstrad, mentionnée) : le CPC démarre dès le premier lancement, sans rien déposer, dans la langue de l'utilisateur quand la ROM existe. L'utilisateur peut choisir la langue et remplacer les ROMs par les siennes ; la ROM chargée est reconnue et affichée. | M | REC-APP-006 |
| EX-APP-007 | Les menus, messages et aides de l'émulateur existent en français, en anglais et en espagnol ; par défaut dans la langue du système, à défaut celle du clavier ; l'utilisateur peut choisir. | M | REC-APP-007 |
| EX-APP-008 | Des médias d'origine d'Amstrad, libres d'emploi avec son autorisation, sont livrés avec l'application pour l'essayer aussitôt, sans rien télécharger. | S | REC-APP-008 |
| EX-APP-009 | Un débutant trouve sans peine où déposer ses ROMs, disquettes et cassettes, même sous Linux où le dossier est peu visible : l'émulateur lui montre ce dossier, l'ouvre dans son gestionnaire de fichiers et lui permet d'aller chercher un fichier téléchargé sans le déplacer. | S | REC-APP-009 |

## Émulation (EX-EMU)

| ID | Exigence | Prio | Recette |
|---|---|---|---|
| EX-EMU-001 | Le CPC464, le CPC664 et le CPC6128 sont émulés. | M | REC-EMU-001 |
| EX-EMU-002 | Le 464+ et le 6128+ sont émulés (ASIC, cartouches). | M | REC-EMU-002 |
| EX-EMU-003 | Le processeur Z80 est exact, y compris son comportement non documenté. | M | REC-EMU-003 |
| EX-EMU-004 | La synchronisation est exacte à la microseconde, pour que les démos à effets de raster fonctionnent. | M | REC-EMU-004 |
| EX-EMU-005 | Les disquettes DSK et EDSK sont lues et écrites, y compris les protections usuelles. | M | REC-EMU-005 |
| EX-EMU-006 | Les cassettes CDT et TZX se chargent à vitesse réelle, avec une option turbo. | M | REC-EMU-006 |
| EX-EMU-007 | Les snapshots SNA se chargent et se sauvegardent. | S | REC-EMU-007 |
| EX-EMU-008 | Le son AY-3-8912 est fidèle (enveloppes, bruit, volumes logarithmiques). | M | REC-EMU-008 |
| EX-EMU-009 | Les extensions mémoire de 256 et 512 Ko (DK'tronics) sont émulées. | C | REC-EMU-009 |
| EX-EMU-010 | Le Multiface II (Romantic Robot) est émulé : bouton STOP, menu du boîtier, retour au programme. | C | REC-EMU-010 |

## Hyperviseur (EX-HYP)

| ID | Exigence | Prio | Recette |
|---|---|---|---|
| EX-HYP-001 | Une touche dédiée met l'émulation en pause et ouvre les menus, à tout moment. | M | REC-HYP-001 |
| EX-HYP-002 | Les menus permettent de choisir le modèle, la configuration RAM et ROM, et de faire un reset. | M | REC-HYP-002 |
| EX-HYP-003 | Les menus permettent d'insérer et d'éjecter disquettes, cassettes et cartouches via un navigateur de fichiers. | M | REC-HYP-003 |
| EX-HYP-004 | Les menus permettent de choisir l'agencement du clavier hôte (AZERTY, QWERTY, QWERTZ) et le mode positionnel ou symbolique. | M | REC-HYP-004 |
| EX-HYP-005 | Les menus permettent de régler la vidéo : couleur ou moniteur vert, scanlines, mise à l'échelle. | S | REC-HYP-005 |
| EX-HYP-006 | La configuration est conservée d'un démarrage à l'autre (carte SD sur le Pi, fichier de configuration sur PC). | M | REC-HYP-006 |
| EX-HYP-007 | Les actions courantes sont accessibles par les touches F1 à F12, sans passer par les menus (aide, plein écran, capture d'écran, cassette, retourner la disquette, reset, snapshot rapide, joystick, accélération, médias). | S | REC-HYP-007 |
| EX-HYP-008 | Les médias (disquettes, cassettes, snapshots, cartouches, ROMs) se chargent directement depuis les archives ZIP dans lesquelles ils circulent, sans décompression préalable. | S | REC-HYP-008 |
| EX-HYP-009 | Une manette USB moderne (croix, stick, boutons A, B, X, Y, Start, Select) sert de joystick du CPC, sur PC comme sur Pi : directions, deux boutons de tir, Start ouvre le menu (où la manette navigue), Select appuie sur Espace. Deux manettes jouent à deux ; le menu montre quelle manette est quel joystick et permet de les échanger. | M | REC-HYP-011 |

## Réseau et stockage (EX-NET)

Sur PC comme sur Pi, le réseau vient de Linux (ou de l'OS du PC) : l'émulateur n'a pas de pile réseau propre.

| ID | Exigence | Prio | Recette |
|---|---|---|---|
| EX-NET-001 | Les fichiers peuvent être lus et écrits sur la carte SD (FAT32). | M | REC-NET-001 |
| EX-NET-002 | Les fichiers peuvent être récupérés par le réseau local, en HTTP. | S | REC-NET-002 |
| EX-NET-003 | Les fichiers peuvent être récupérés sur des partages SMB2 et NFSv3. | C | REC-NET-003 |
| EX-NET-004 | Le Pi se connecte en Ethernet ou en Wi-Fi (WPA2), réglé depuis le menu F12 (page Réseau), ou par un fichier de la carte SD (`wifi.txt`) en repli. | S | REC-NET-004 |
| EX-NET-005 | L'adresse IP est obtenue par DHCP ou configurée en statique. | M | REC-NET-005 |
| EX-NET-006 | Les fichiers de la carte SD se gèrent depuis le menu F12 (page Carte SD) : parcourir, renommer, supprimer, copier, créer un dossier, voir l'espace libre. | S | REC-NET-006 |
| EX-NET-007 | Une interface web servie par l'émulateur, inspirée de celle de la carte M4, permet depuis un PC du réseau local d'envoyer et de récupérer des fichiers, de faire un reset, d'insérer un média et de changer la configuration. | S | REC-NET-007 |

La carte M4 n'est pas émulée : le menu F12 et l'interface web en reprennent les services côté hôte, et le CPC ne voit que les médias montés. Seuls les rares logiciels CPC écrits pour la M4 (clients réseau, `|HTTPGET`) en auraient besoin, et sa ROM n'a pas de licence publiée.

## Débogage (EX-DBG)

| ID | Exigence | Prio | Recette |
|---|---|---|---|
| EX-DBG-001 | Un outil de développement lit et modifie les registres du Z80 et la mémoire vive du CPC émulé, depuis un autre programme du même ordinateur. | S | REC-DBG-001 |
| EX-DBG-002 | Cet outil arrête et relance le CPC, avance d'une instruction, pose des points d'arrêt et surveille des adresses. | S | REC-DBG-001 |
| EX-DBG-003 | Cet accès est éteint par défaut, fermé au réseau, et ne ralentit pas l'émulation quand il ne sert pas. | M | REC-DBG-002 |
| EX-DBG-004 | Pendant un débogage, l'écran montre d'un coup d'œil où en est la machine ; en usage ordinaire, rien ne couvre l'image. | S | REC-DBG-003 |

## Contraintes (EX-CTR)

| ID | Contrainte |
|---|---|
| EX-CTR-001 | Le code est en Rust. Sur Pi, le système sous l'émulateur est un Linux minimal construit avec Buildroot (noyau du dépôt Raspberry Pi, BusyBox), sans bureau. |
| EX-CTR-002 | Aucune ROM ni aucun média protégé n'est distribué avec le projet. |
| EX-CTR-003 | L'émulateur et l'hyperviseur sont testables sur PC, sans Raspberry Pi. |
| EX-CTR-004 | L'émulation et l'hyperviseur sont communs à toutes les cibles (PC et Pi) : seule la couche `platform-api` change. |
