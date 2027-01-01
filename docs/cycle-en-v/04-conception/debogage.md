# CD-DBG — Débogage à distance (serveur GDB)

Architecture : AR-DBG. Exigences : EX-DBG-001 à 004. Spécifications : SP-DBG-001 à 008.

Un outil de développement (client GDB, éditeur de programmes) lit et modifie les registres et la mémoire du CPC par le
protocole « GDB Remote Serial Protocol » sur TCP. La crate `gdbstub` (sans `std`) traite le protocole.

| Couche | Module | Rôle |
|---|---|---|
| Cœur | `cpc-core::debug` | Points d'arrêt, surveillance, pas à pas, accès à la mémoire ; aucun protocole |
| Protocole | `hypervisor::gdb` | Description du Z80, cible `gdbstub` sur `Session` ; aucun réseau, testable octet par octet |
| Transport | `host-common::gdb` | Serveur TCP : un fil par client, la machine reste sur le fil principal |

## Cœur (`cpc-core::debug`)

| ID | Élément | Test |
|---|---|---|
| CD-DBG-001 | `Debugger` : points d'arrêt (adresses vues du CPU), zones surveillées (lecture, écriture ou les deux) et raison de l'arrêt (`Stop`). Une machine sans débogueur utilise `run_frame`, inchangé : aucun coût. `run_frame_debug` sans point d'arrêt donne exactement le même état que `run_frame`. `run_until_debug` est le pendant de `run_until`, pour une trame exécutée par morceaux (CD-SES-014). | `debug_frame_is_identical` |
| CD-DBG-002 | Un point d'arrêt agit avant l'instruction, en RAM comme en ROM (rien n'est écrit en mémoire). Il est ignoré quand le prochain pas n'exécute pas l'instruction en PC : interruption ou NMI acceptée, ou `HALT` en attente (PC pointe alors après le `HALT`). | `breakpoint_in_ram_and_rom`, `breakpoint_waits_for_interrupt`, `breakpoint_after_halt` |
| CD-DBG-003 | À la reprise, l'instruction sous le point d'arrêt s'exécute avant que ce point n'agisse de nouveau, même si une interruption passe d'abord. Exception : machine arrêtée pendant un `HALT`, PC est déjà sur l'instruction suivante, pas encore atteinte ; un point d'arrêt y agit. | `breakpoint_in_ram_and_rom`, `breakpoint_waits_for_interrupt`, `resume_inside_halt_keeps_breakpoint` |
| CD-DBG-004 | Surveillance : l'arrêt suit l'instruction qui a fait l'accès et donne l'adresse. La lecture des opcodes ne compte pas ; celle des opérandes compte (même cycle de bus qu'une donnée). | `watchpoints` |
| CD-DBG-005 | Pas à pas : une instruction, ou l'entrée dans l'interruption si elle est acceptée. Sur un `HALT` en attente, le pas va jusqu'à l'interruption qui le réveille, avec une limite de 40 000 µs. | `single_step` |
| CD-DBG-006 | Mémoire (`peek`, `poke`) : &00000 à &0FFFF, ce que voit le CPU (ROMs, banques, ASIC, Multiface ; écrire sur une ROM écrit dans la RAM dessous) ; à partir de &10000, la RAM physique à plat, toujours la RAM (&1C000 = écran habituel). Au-delà de la RAM installée : refusé. GDB réduit lui-même ses adresses à 16 bits pour un Z80 : depuis sa console, la RAM à plat s'atteint par un paquet brut (`maintenance packet m1c000,2`). | `debug_memory_views` |
| CD-DBG-007 | Image à l'arrêt (`Hardware::still_image`) : un arrêt tombe au milieu du balayage, et le haut comme le bas de l'image peuvent dater d'avant les dernières écritures. Une copie du matériel, sans le Z80, avance donc jusqu'à une image entière, peinte avec la mémoire, les encres et le CRTC du moment ; la machine ne change pas. Limite : les effets faits par le programme pendant le balayage (changement de mode ou d'encres sous interruption) ne sont pas rejoués. | `still_image_is_complete` |
| CD-DBG-008 | Points d'arrêt « logiciels » (`Z0`) et « matériels » (`Z1`) : même effet, mais tenus à part, chacun s'enlève seul et l'arrêt annonce sa sorte (`swbreak`, `hwbreak`). Poser deux fois le même point ou la même surveillance équivaut à une fois, comme le demande le protocole. | `int_031_breakpoints_are_idempotent` |

## Session et protocole (`hypervisor`)

| ID | Élément | Test |
|---|---|---|
| CD-DBG-010 | `Session::debugger` : présent tant qu'un client est connecté. Il ne dépend pas de la machine : il survit à la mise sous tension et aux snapshots. Arrêtée par le débogueur, la session montre l'image de CD-DBG-007, recalculée à chaque présentation (une écriture du client à l'écran se voit donc aussitôt), et le pictogramme de CD-DBG-015 ; rien n'est émulé, aucun son n'est demandé ; le menu F12 reste utilisable. Un arrêt interrompt les trames de l'accélération (F9). En marche, les touches arrivent à leur instant dans la trame, comme sans débogueur (CD-SES-014). | INT-031, `dated_keys_with_debugger` |
| CD-DBG-011 | Registres, dans l'ordre et la taille de `org.gnu.gdb.z80.cpu` : af, bc, de, hl, sp (16 bits), pc (32 bits), ix, iy, af', bc', de', hl', ir (16 bits ; I en octet haut, R en octet bas), petit-boutiste, 28 octets. Dans la description, pc est un entier (`uint32`) : pour GDB, un pointeur du Z80 fait 2 octets quelle que soit la taille annoncée, et il refuserait le paquet des registres. Écrire PC réveille un `HALT`. | `register_packet`, INT-031 |
| CD-DBG-012 | Connexion : arrêt de la machine. Détachement, fermeture ou erreur de protocole : points d'arrêt effacés, la machine repart. « kill » ne ferme pas l'émulateur ; il reçoit `OK` avant la fermeture, que GDB attend. | INT-031, INT-032 |
| CD-DBG-013 | En marche, seule l'interruption (octet &03) est acceptée, comme le veut GDB ; elle arrête la machine entre deux trames. | INT-031 |
| CD-DBG-014 | `monitor reset` : reset du CPC, machine toujours arrêtée. `monitor state` : ROMs, banque de RAM, mode écran, registres du CRTC. `monitor debug on`, `off`, `end` : voir CD-DBG-015. Autre commande : liste des commandes. | INT-031, INT-033 |
| CD-DBG-015 | Pictogramme (`ui::draw_debug_icon`), dessiné sur une copie de l'image, 48 × 48 points à l'écran, en haut à droite, sur une pastille sombre translucide. Le client annonce ce qu'il fait par `monitor debug` : `on` (débogage, état de départ : un client GDB ordinaire débogue), `off` (il observe seulement), `end` (le programme est terminé). Arrêtée : pause, qui clignote lentement ; arrêtée avec `end` : carré rouge, qui pulse ; en marche avec `on` : lecture, qui pulse ; en marche avec `off` ou `end` : rien. Rien non plus sur le menu F12. L'animation suit les images présentées (50 par seconde), elle continue donc machine arrêtée. | INT-033 |
| INT-034 | Image à l'arrêt : ce que le client écrit dans la mémoire écran se voit aussitôt, sans que la machine avance. |
| INT-035 | Menu F12 : serveur ouvert, déplacé, arrêté, port déjà pris ; client déconnecté et machine libérée ; port enregistré, activation non. Puis, avec le réseau, port rendu aussitôt. |
| CD-DBG-016 | Serveur commandé par le menu F12 (CD-MNU-009). L'ouvrir ou l'arrêter vaut pour la session : il est toujours éteint au démarrage suivant (EX-DBG-003). Son port est enregistré (`gdb_port`), sauf celui de `--gdb`, qui ne vaut que pour la session. Arrêter ou déplacer le serveur déconnecte le client et libère la machine. Port refusé : message, l'ancien serveur et son client restent. | INT-035 |

## Transport (`host-common::gdb`) et application PC

| ID | Élément | Test |
|---|---|---|
| CD-DBG-020 | `--gdb PORT` : serveur sur 127.0.0.1 seulement, absent par défaut, jamais enregistré dans la configuration. Port occupé : erreur au démarrage. Le menu F12 peut ensuite l'arrêter ou le déplacer (CD-DBG-016). | INT-032 |
| CD-DBG-021 | Un seul client ; une seconde connexion est refermée aussitôt. Un client qui ne lit plus ses réponses est déconnecté après 1 s. | INT-032 |
| CD-DBG-022 | L'attente de la trame suivante sert à répondre au client : une demande est traitée dès son arrivée, sans attendre la trame suivante. L'application PC coupe cette attente toutes les 2 ms pour relever et dater les événements de SDL (CD-DSK-023). | INT-032 |
| CD-DBG-023 | Un client qui suit des variables fait pause, lecture, reprise plusieurs fois par seconde. Si la pause arrive à la fin de l'attente, celle-ci est prolongée de 15 ms au plus, jusqu'à la reprise : aucune trame n'est perdue et le pictogramme de pause n'apparaît pas. De même après un point d'arrêt, que le client peut passer aussitôt. La cadence (CD-DSK-004) rattrape ce retard. | `short_pause_loses_no_frame` |
| CD-DBG-024 | `GdbServer` détruit : le fil qui accepte les clients est réveillé par une connexion locale et se termine, le port est aussitôt réutilisable ; tout client, même pas encore servi, est déconnecté. | `stopped_server_frees_port` |

## Tests d'intégration

| ID | Description |
|---|---|
| INT-031 | Plate-forme factice, sans réseau : connexion, registres, mémoire, point d'arrêt, surveillance, pas à pas, interruption, commandes `monitor`, mise sous tension, détachement. |
| INT-032 | Vrai client TCP : réponse, second client refusé, fermeture brutale puis reprise de la machine, nouvelle connexion. |
| INT-033 | Pictogrammes : chaque état montre le sien, et lui seul ; l'image est intacte sans client, avec `debug off` en marche, et après le détachement ; l'animation avance machine arrêtée. |
