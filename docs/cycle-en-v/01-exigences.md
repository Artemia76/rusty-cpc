# 01 — Exigences (besoin utilisateur)

Priorité : **M** (obligatoire), **S** (souhaitable), **C** (confort).

## Plate-forme (EX-PLT)

| ID | Exigence | Prio | Recette |
|---|---|---|---|
| EX-PLT-001 | Le système démarre sur un Raspberry Pi 4 (64 bits) depuis une carte SD, sans Linux. | M | REC-PLT-001 |
| EX-PLT-002 | Le système est installable par simple écriture d'une image sur carte SD (dd, Raspberry Pi Imager). | M | REC-PLT-002 |
| EX-PLT-003 | L'émulateur est prêt (écran BASIC) en moins de 5 s après la mise sous tension. | S | REC-PLT-003 |
| EX-PLT-004 | La sortie vidéo est en HDMI à 50 Hz, et l'image reste fluide, sans déchirure. | M | REC-PLT-004 |
| EX-PLT-005 | Le son sort par HDMI ou par le jack 3,5 mm, sans craquement. | M | REC-PLT-005 |
| EX-PLT-006 | Un clavier USB et une manette USB sont pris en charge. | M | REC-PLT-006 |
| EX-PLT-007 | Étape intermédiaire : l'application tourne sur un Raspberry Pi 4 sous Raspberry Pi OS Lite (sans bureau), démarre directement sur l'émulateur, en plein écran. | S | REC-PLT-007 |

## Application PC (EX-APP)

| ID | Exigence | Prio | Recette |
|---|---|---|---|
| EX-APP-001 | L'émulateur est livré comme application PC simple pour Linux, Windows et macOS, avec les mêmes menus et la même configuration que sur le Pi. Chaque système a son installateur : programme d'installation sous Windows, image disque sous macOS, paquet `.deb` et AppImage sous Linux, paquets AUR sous Arch Linux. | M | REC-APP-001 |
| EX-APP-002 | L'application s'installe sans compilation (binaire ou paquet) et trouve ses médias dans un dossier configurable. | M | REC-APP-002 |
| EX-APP-003 | Une fois installée, l'application range ses fichiers aux emplacements prévus par chaque système (configuration, données, documents de l'utilisateur) ; les médias de l'utilisateur sont dans un dossier visible de ses Documents. Une version portable garde tout à côté de l'exécutable. | M | REC-APP-003 |
| EX-APP-004 | Un média (disquette, cassette, snapshot, cartouche, archive ZIP) s'ouvre par double-clic dans le gestionnaire de fichiers ou par glisser-déposer sur la fenêtre. | S | REC-APP-004 |
| EX-APP-005 | Les installateurs de chaque version sont produits automatiquement, à partir du dépôt, sans intervention manuelle. | S | REC-APP-005 |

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

## Réseau et stockage (EX-NET)

| ID | Exigence | Prio | Recette |
|---|---|---|---|
| EX-NET-001 | Les fichiers peuvent être lus sur la carte SD (FAT32). | M | REC-NET-001 |
| EX-NET-002 | Les fichiers peuvent être récupérés par Ethernet, en HTTP et en TFTP. | M | REC-NET-002 |
| EX-NET-003 | Les fichiers peuvent être récupérés sur des partages SMB2 et NFSv3. | S | REC-NET-003 |
| EX-NET-004 | Le réseau fonctionne en Wi-Fi (WPA2). | C | REC-NET-004 |
| EX-NET-005 | L'adresse IP est obtenue par DHCP ou configurée en statique. | M | REC-NET-005 |

## Contraintes (EX-CTR)

| ID | Contrainte |
|---|---|
| EX-CTR-001 | Le code est en Rust, plus de l'assembleur AArch64 pour le démarrage. |
| EX-CTR-002 | Aucune ROM ni aucun média protégé n'est distribué avec le projet. |
| EX-CTR-003 | L'émulateur et l'hyperviseur sont testables sur PC, sans Raspberry Pi. |
| EX-CTR-004 | L'émulation et l'hyperviseur sont communs à toutes les cibles (PC, Pi sous Linux, Pi natif) : seule la couche `platform-api` change. |
