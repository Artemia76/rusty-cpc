//! Racines de `sd:/rusty-cpc/` sur l'hôte et premier lancement (CD-DSK-013, CD-DSK-015, CD-HCO-001, CD-HCO-004).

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

/// Contenu de `roms/LISEZMOI.txt`.
pub const README_ROMS: &str = "\
Rusty CPC - ROMs systeme

Les ROMs du CPC ne sont pas fournies avec l'application (droits d'auteur).
Deposez ici les fichiers suivants :

  CPC464     cpc464.rom   (OS 1.0 + BASIC 1.0, 32 Ko)
  CPC664     cpc664.rom   (OS + BASIC 1.1, 32 Ko) et amsdos.rom (16 Ko)
  CPC6128    cpc6128.rom  (OS + BASIC 1.1, 32 Ko) et amsdos.rom (16 Ko)

Pour le 464+ et le 6128+, la cartouche systeme AmstradPlus.f4.cpr va dans
le dossier cartridges/ des documents de Rusty CPC.
";

/// Sous-dossiers des documents de l'utilisateur.
pub const DOC_DIRS: [&str; 5] = ["disks", "tapes", "cartridges", "snapshots", "screenshots"];

/// Premier lancement : dossiers et `roms/LISEZMOI.txt`. CD-DSK-015.
pub fn first_run(l: &Layout) -> std::io::Result<()> {
    std::fs::create_dir_all(&l.config)?;
    std::fs::create_dir_all(l.roms())?;
    for d in DOC_DIRS {
        std::fs::create_dir_all(l.docs.join(d))?;
    }
    let readme = l.roms().join("LISEZMOI.txt");
    if !readme.exists() {
        std::fs::write(readme, README_ROMS.replace('\n', if cfg!(windows) { "\r\n" } else { "\n" }))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// L'image du Pi contient déjà `roms/LISEZMOI.txt` : même texte. Vérifie : CD-PIS-005
    #[test]
    fn pi_image_roms_readme_matches() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../pi/board/rusty-cpc/rustycpc/roms/LISEZMOI.txt");
        let Ok(text) = std::fs::read_to_string(path) else {
            return; // sources sans l'arbre pi/ (paquet)
        };
        assert_eq!(text.replace("\r\n", "\n"), README_ROMS);
    }

    /// Vérifie : CD-DSK-015
    #[test]
    fn first_run_creates_folders() {
        let root = std::env::temp_dir().join(format!("rusty-cpc-first-{}", std::process::id()));
        let l = Layout { config: root.join("c"), data: root.join("d"), docs: root.join("p"), origin: Origin::System };
        first_run(&l).unwrap();
        assert!(root.join("c").is_dir());
        assert!(root.join("d/roms/LISEZMOI.txt").is_file());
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
