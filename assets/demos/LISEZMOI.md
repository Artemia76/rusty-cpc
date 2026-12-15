# Cassette de démonstration incluse

« Welcome to Amsoft » (Amsoft, 1984) : la cassette de démonstration livrée avec les CPC 464.
Face A : démonstration continue (graphismes, sons) ; face B : initiation au clavier. Écrite pour le
464 (d'après la fiche d'archive, la démonstration « Home runner » plante sur les autres modèles).

Les deux faces sont incluses dans l'exécutable de Rusty CPC (`host_common::layout::DEMOS`) et
copiées dans le dossier `tapes/` de l'utilisateur quand ce dossier est créé (premier lancement,
version portable) ; l'image du Pi les contient déjà. Effacées, elles ne reviennent pas.

## Droits

Copyright (C) 1984 Amsoft (Amstrad Consumer Electronics plc). Ces fichiers ne sont pas sous la
licence GPL du projet.

Amstrad a autorisé les émulateurs à inclure des images de son code protégé, ROMs et logiciels du
CPC, à condition que les messages de copyright restent inchangés et que le programme ou sa
documentation indique cette autorisation et les droits conservés par Amstrad (message de Cliff
Lawson, Amstrad plc, 1999 ; les parties de Locomotive Software, comme le BASIC, en sont exclues).
Les fichiers sont diffusés sans modification, avec l'autorisation d'Amstrad, qui en conserve les
droits.

## Fichiers

Transfert de 2019 (bloc d'information : CSW2CDT 20170409) de la cassette d'origine.

| Fichier | Contenu | Taille | CRC-32 | SHA-1 |
|---|---|---|---|---|
| `Welcome to Amsoft (1984) (Side A).cdt` | Face A, programme `WELCOME 1` (26 blocs) | 29 848 | `cdff71cf` | `a28b0b45116eb9a378bf3cb2fe151b87f50637a7` |
| `Welcome to Amsoft (1984) (Side B).cdt` | Face B, programme `WELCOME 2` (22 blocs) | 23 818 | `aa8a6ba3` | `5bb7d92f785b61f387a5820084a2032439d131c1` |

Vérification : test système SYS-MED-007 (chargement complet des deux faces sur 464) et test unitaire
`demos_are_the_originals` (empreintes).
