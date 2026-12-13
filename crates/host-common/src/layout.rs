//! Racines de `sd:/rusty-cpc/` sur l'hôte et premier lancement (CD-DSK-013, CD-DSK-015, CD-HCO-001, CD-HCO-004).

use crate::i18n::Ui;
use std::path::PathBuf;

/// D'où viennent les emplacements.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// `--media DIR`
    Argument,
    /// `RUSTY_CPC_MEDIA`
    Variable,
    /// `media/` à côté de l'exécutable.
    Portable,
    /// `./media/roms` : lancement depuis le dépôt.
    Repository,
    /// Dossiers du système.
    System,
}

/// Racines de `sd:/rusty-cpc/` sur l'hôte. CD-DSK-013.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    /// `config.ini`
    pub config: PathBuf,
    /// `roms/` (les documents, ou l'ancien dossier de données : CD-DSK-013)
    pub data: PathBuf,
    /// `disks/`, `tapes/`, `cartridges/`, `snapshots/`, `screenshots/`
    pub docs: PathBuf,
    pub origin: Origin,
}

impl Layout {
    pub fn single(root: PathBuf, origin: Origin) -> Layout {
        Layout { config: root.clone(), data: root.clone(), docs: root, origin }
    }

    pub fn roms(&self) -> PathBuf {
        self.data.join("roms")
    }
}

/// Contenu de `roms/LISEZMOI.txt` (notice en français).
pub const README_ROMS: &str = "\
Rusty CPC - ROMs systeme

Les ROMs systeme du CPC sont incluses dans Rusty CPC, avec l'autorisation
d'Amstrad : 464, 664 et 6128 en anglais, 6128 en francais et en espagnol,
cartouche des 464+ et 6128+ en anglais et en francais. La langue suit le
clavier ; elle se change dans le menu Machine (F12).

Une ROM deposee ici sous l'un de ces noms remplace celle incluse :

  CPC464     cpc464.rom    (OS 1.0 + BASIC 1.0, 32 Ko)
  CPC664     cpc664.rom    (OS + BASIC 1.1, 32 Ko)
  CPC6128    cpc6128.rom   (OS + BASIC 1.1, 32 Ko)
  664, 6128  amsdos.rom    (16 Ko)

Autres langues : suffixe f (francais), sp (espagnol) ou s (suedois),
par exemple cpc6128f.rom, cpc464sp.rom, cpc6128s.rom.

Cartouche systeme des Plus, dans le dossier cartridges/ des documents :
AmstradPlus.v4.cpr (anglais), AmstradPlus.f4.cpr (francais),
AmstradPlus.s4.cpr (espagnol).

ROMs du CPC : (C) Amstrad plc ; BASIC et AMSDOS : (C) Locomotive Software.
";

/// Contenu de `roms/README.txt` (notice en anglais).
pub const README_ROMS_EN: &str = "\
Rusty CPC - system ROMs

The CPC system ROMs are included in Rusty CPC, with the permission of
Amstrad: 464, 664 and 6128 in English, 6128 in French and Spanish,
464+ and 6128+ cartridge in English and French. The language follows
the keyboard; it can be changed in the Machine menu (F12).

A ROM placed here under one of these names replaces the included one:

  CPC464     cpc464.rom    (OS 1.0 + BASIC 1.0, 32 KB)
  CPC664     cpc664.rom    (OS + BASIC 1.1, 32 KB)
  CPC6128    cpc6128.rom   (OS + BASIC 1.1, 32 KB)
  664, 6128  amsdos.rom    (16 KB)

Other languages: suffix f (French), sp (Spanish) or s (Swedish),
for example cpc6128f.rom, cpc464sp.rom, cpc6128s.rom.

Plus system cartridge, in the cartridges/ folder of the documents:
AmstradPlus.v4.cpr (English), AmstradPlus.f4.cpr (French),
AmstradPlus.s4.cpr (Spanish).

CPC ROMs: (C) Amstrad plc; BASIC and AMSDOS: (C) Locomotive Software.
";

/// Contenu de `roms/LEEME.txt` (notice en espagnol).
pub const README_ROMS_ES: &str = "\
Rusty CPC - ROMs del sistema

Las ROMs del sistema del CPC vienen incluidas en Rusty CPC, con el
permiso de Amstrad: 464, 664 y 6128 en ingles, 6128 en frances y en
espanol, cartucho de los 464+ y 6128+ en ingles y en frances. El idioma
sigue al teclado; se cambia en el menu Maquina (F12).

Una ROM colocada aqui con uno de estos nombres sustituye a la incluida:

  CPC464     cpc464.rom    (OS 1.0 + BASIC 1.0, 32 KB)
  CPC664     cpc664.rom    (OS + BASIC 1.1, 32 KB)
  CPC6128    cpc6128.rom   (OS + BASIC 1.1, 32 KB)
  664, 6128  amsdos.rom    (16 KB)

Otros idiomas: sufijo f (frances), sp (espanol) o s (sueco),
por ejemplo cpc6128f.rom, cpc464sp.rom, cpc6128s.rom.

Cartucho del sistema de los Plus, en la carpeta cartridges/ de los
documentos: AmstradPlus.v4.cpr (ingles), AmstradPlus.f4.cpr (frances),
AmstradPlus.s4.cpr (espanol).

ROMs del CPC: (C) Amstrad plc; BASIC y AMSDOS: (C) Locomotive Software.
";

/// Notices des ROMs écrites dans `roms/` : (fichier, texte) pour chaque langue. CD-DSK-015.
pub const ROMS_NOTICES: [(&str, &str); 3] =
    [("LISEZMOI.txt", README_ROMS), ("README.txt", README_ROMS_EN), ("LEEME.txt", README_ROMS_ES)];

/// Notice des ROMs dans la langue `ui` : (fichier, texte).
pub fn roms_notice(ui: Ui) -> (&'static str, &'static str) {
    ROMS_NOTICES[match ui {
        Ui::Fr => 0,
        Ui::En => 1,
        Ui::Es => 2,
    }]
}

/// Sous-dossiers des documents de l'utilisateur.
pub const DOC_DIRS: [&str; 5] = ["disks", "tapes", "cartridges", "snapshots", "screenshots"];

/// Premier lancement : dossiers et notices des ROMs (`roms/LISEZMOI.txt`, `README.txt`,
/// `LEEME.txt`), chacune écrite si elle manque. CD-DSK-015.
pub fn first_run(l: &Layout) -> std::io::Result<()> {
    std::fs::create_dir_all(&l.config)?;
    std::fs::create_dir_all(l.roms())?;
    for d in DOC_DIRS {
        std::fs::create_dir_all(l.docs.join(d))?;
    }
    for (file, text) in ROMS_NOTICES {
        let path = l.roms().join(file);
        if !path.exists() {
            std::fs::write(path, text.replace('\n', if cfg!(windows) { "\r\n" } else { "\n" }))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// L'image du Pi contient déjà les notices de `roms/` : mêmes textes. Vérifie : CD-PIS-005
    #[test]
    fn pi_image_roms_readme_matches() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../pi/board/rusty-cpc/rustycpc/roms");
        if !std::path::Path::new(dir).is_dir() {
            return; // sources sans l'arbre pi/ (paquet)
        }
        for (file, text) in ROMS_NOTICES {
            let on_image = std::fs::read_to_string(format!("{dir}/{file}")).unwrap_or_else(|_| panic!("{file} absent"));
            assert_eq!(on_image.replace("\r\n", "\n"), text, "{file}");
        }
    }

    /// Vérifie : CD-DSK-015
    #[test]
    fn first_run_creates_folders() {
        let root = std::env::temp_dir().join(format!("rusty-cpc-first-{}", std::process::id()));
        let l = Layout { config: root.join("c"), data: root.join("d"), docs: root.join("p"), origin: Origin::System };
        first_run(&l).unwrap();
        assert!(root.join("c").is_dir());
        for (file, _) in ROMS_NOTICES {
            assert!(root.join("d/roms").join(file).is_file(), "{file}");
        }
        assert!(std::fs::read_to_string(root.join("d/roms/LEEME.txt")).unwrap().contains("ROMs del sistema"));
        for d in DOC_DIRS {
            assert!(root.join("p").join(d).is_dir(), "{d}");
        }
        // un LISEZMOI existant n'est pas remplacé
        std::fs::write(root.join("d/roms/LISEZMOI.txt"), "perso").unwrap();
        first_run(&l).unwrap();
        assert_eq!(std::fs::read_to_string(root.join("d/roms/LISEZMOI.txt")).unwrap(), "perso");
        std::fs::remove_dir_all(&root).unwrap();
    }
}
