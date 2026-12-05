# CD-MF2 — Multiface II (`crates/cpc-core/src/multiface.rs`)

Architecture : AR-MAC. Exigence : EX-EMU-010. Spécification : SP-EXT-001.

Le Multiface II de Romantic Robot (1986) se branche sur le port d'extension. Un bouton STOP fige le programme en
cours (NMI) et ouvre le menu du boîtier : sauvegarde sur disquette ou cassette, examen et modification de la mémoire
(« tool »), retour au programme. Le boîtier contient 8 Ko de ROM et 8 Ko de RAM. Il recopie dans sa RAM les registres
en écriture seule du CPC (Gate Array, CRTC, PPI, sélection de ROM), qu'il ne pourrait pas relire.

Références : le comportement est déduit de la ROM du boîtier (révision 1988, CRC `f36086de`, signature
« MULTIFACE 2 » en &0D32) et recoupé avec les implémentations de MAME (`bus/cpc/mface2.cpp`) et Caprice32
(`cap32.cpp`), consultées sans copier de code. Le Multiface II ne fonctionne que sur 464, 664 et 6128 (les Plus avaient
un modèle à part).

| ID | Élément | Test |
|---|---|---|
| CD-MF2-001 | État : ROM de 8 Ko (fournie par l'utilisateur), RAM de 8 Ko, drapeaux `paged` (ROM et RAM visibles), `visible` (les ports répondent) et `stop` (bouton enfoncé, en attente du retour). Après une mise sous tension ou un reset : `paged` et `stop` faux, `visible` vrai ; la RAM est conservée au reset et remise à zéro à la mise sous tension. | `multiface_state` |
| CD-MF2-002 | Mémoire : tant que `paged` est vrai, la ROM occupe &0000-&1FFF et la RAM &2000-&3FFF, que la ROM basse du CPC soit active ou non (le boîtier coupe la ROM et la RAM internes par ROMDIS et RAMDIS). Les écritures en &2000-&3FFF vont à la RAM du boîtier ; en &0000-&1FFF, à la RAM du CPC. | `multiface_paging` |
| CD-MF2-003 | Ports (adresse complète) : écrire en &FEE8 active le boîtier, seulement s'il est `visible` ; écrire en &FEEA le désactive toujours (la ROM rend la main par un `OUT` en &FEEA exécuté après le second appel de &0065, CD-MF2-006). | `multiface_ports` |
| CD-MF2-004 | Espionnage des écritures (octet haut de l'adresse décodé en entier, valeur brute), dans la RAM du boîtier : &7Fxx sélection d'encre (bits 7-6 = 00) → &3FCF ; couleur (01) → &3F90 + ((encre & &10) << 2) + (encre & &0F), l'encre étant celle en &3FCF ; mode et ROMs (10) → &3FEF ; configuration de RAM (11) → &3FFF ; &BCxx registre CRTC choisi → &3CFF ; &BDxx donnée CRTC → &3DB0 + (registre & &0F) ; &F7xx contrôle du PPI → &37FF ; &DFxx sélection de ROM haute → &3AAC. L'espionnage fonctionne même boîtier invisible. | `multiface_snoop` |
| CD-MF2-005 | Bouton STOP : sans effet si `stop` est déjà vrai ; sinon `stop`, `paged` et `visible` deviennent vrais et une NMI est envoyée au Z80, qui saute en &0066 dans la ROM du boîtier. | `multiface_stop_and_invisible`, `multiface_attach` |
| CD-MF2-006 | Invisibilité : la ROM appelle &0065 (un `RET`) deux fois par passage, à l'entrée (&0164) et juste avant de rendre la main (&0C9B). Le boîtier compte les lectures d'opcode en &0065 faites boîtier activé depuis la NMI : à la seconde, il devient invisible et le bouton est réarmé (`stop` faux). Un programme relancé ne peut donc plus l'activer par &FEE8 (ni le détecter), jusqu'au prochain STOP ou reset. | `multiface_stop_and_invisible`, SYS-MF2-001 |
| CD-MF2-007 | Machine : `Machine::attach_multiface(rom)` (modèles classiques seulement ; refusé si la signature « MULTIFACE 2 » manque en &0D32), `Machine::detach_multiface()`, `Machine::multiface_stop()`. Bus : `mem_read`, `mem_write`, `m1_read` et `io_write` passent par le boîtier s'il est présent. | `multiface_attach`, SYS-MF2-001 |
| CD-MF2-008 | État espionné initial : quand le boîtier est branché (`attach_multiface`) ou qu'un snapshot est restauré avec un boîtier présent, sa RAM d'espionnage est remplie depuis l'état courant des puces, comme si les écritures avaient été vues : couleurs des 16 encres et de la bordure (&40 + couleur), sélection d'encre (bordure : &10), registre mode/ROMs (&80 + …), configuration de RAM (&C0 + …), 16 registres CRTC et registre choisi, contrôle du PPI, ROM haute choisie. Sinon un STOP après un branchement à chaud ou un snapshot restaurerait des zéros (CRTC à l'arrêt, plus d'interruptions). | `multiface_seed` |

## Hyperviseur

| ID | Élément | Test |
|---|---|---|
| CD-MF2-010 | Configuration : `[machine] multiface = chemin de la ROM` (vide : pas de Multiface). Menu Machine : « Multiface II : fichier / (aucun) » ouvre le navigateur des ROMs, dont la première ligne « (retirer le Multiface) » le retire. Le choix prend effet immédiatement : le boîtier est branché à chaud (son espionnage part de l'état des puces, CD-MF2-008) ou débranché (`Machine::detach_multiface`), sans mise sous tension ; s'il est en cours d'utilisation (bouton STOP enfoncé), il n'est retiré qu'à la mise sous tension suivante. Sur un Plus, le menu affiche « Multiface II : 464, 664 et 6128 seulement ». Maj+F12 sans boîtier mais avec une ROM configurée (illisible ou modèle Plus) donne le même message que sans ROM. ROM illisible ou sans signature : la machine démarre sans boîtier et le menu affiche un message. | `multiface_menu`, INT-017 |
| CD-MF2-011 | Maj+F12 : bouton STOP (CD-HOT). Sans Multiface, le bandeau indique « Pas de Multiface (menu Machine) ». F12 seule garde son rôle (menu de l'hyperviseur). | INT-017 |

## Tests d'intégration et système

| ID | Description |
|---|---|
| INT-017 | Plate-forme factice, ROM de Multiface synthétique (signature, `RET` en &0065, boucle en &0066) : choix de la ROM par le menu, branché aussitôt (sans mise sous tension), Maj+F12 → le PC est dans la ROM du boîtier ; sans boîtier, le bandeau le dit. |
| SYS-MF2-001 | 6128 avec les ROMs réelles et la ROM du Multiface II (ignoré si absente) : un programme BASIC tourne ; STOP ouvre le menu du boîtier ; la touche de retour rend la main ; le programme continue ; le boîtier est alors invisible (&FEE8 ne l'active plus). |
