//! Emplacements des fichiers de l'utilisateur selon le système (SP-APP-001, SP-APP-002).
//! Conception : docs/cycle-en-v/04-conception/clavier-desktop.md (CD-DSK-013, CD-DSK-015).

use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Os {
    Linux,
    Windows,
    Mac,
}

impl Os {
    pub const fn current() -> Os {
        if cfg!(target_os = "windows") {
            Os::Windows
        } else if cfg!(target_os = "macos") {
            Os::Mac
        } else {
            Os::Linux
        }
    }

    /// Nom du dossier de l'application dans les dossiers du système.
    fn app_dir(self) -> &'static str {
        match self {
            Os::Linux => "rusty-cpc",
            Os::Windows | Os::Mac => "Rusty CPC",
        }
    }
}

/// Ce que le système dit de l'utilisateur et du lancement.
pub struct Env<'a> {
    pub os: Os,
    /// `--media DIR`
    pub media_arg: Option<PathBuf>,
    /// Variable `RUSTY_CPC_MEDIA`
    pub media_var: Option<PathBuf>,
    /// Dossier de l'exécutable.
    pub exe_dir: Option<PathBuf>,
    /// Dossier courant.
    pub cwd: PathBuf,
    /// Dossiers de base du système (crate `dirs`) : configuration, données, documents.
    pub config_dir: Option<PathBuf>,
    pub data_dir: Option<PathBuf>,
    pub documents_dir: Option<PathBuf>,
    pub is_dir: &'a dyn Fn(&Path) -> bool,
    /// Le dossier contient au moins un fichier `.rom`.
    pub has_roms: &'a dyn Fn(&Path) -> bool,
}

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

/// Choix des emplacements. CD-DSK-013.
pub fn layout(env: &Env) -> Result<Layout, String> {
    if let Some(d) = &env.media_arg {
        return Ok(Layout::single(d.clone(), Origin::Argument));
    }
    if let Some(d) = &env.media_var {
        return Ok(Layout::single(d.clone(), Origin::Variable));
    }
    if let Some(d) = env.exe_dir.as_ref().map(|e| e.join("media")).filter(|d| (env.is_dir)(d)) {
        return Ok(Layout::single(d, Origin::Portable));
    }
    let repo = env.cwd.join("media");
    if (env.is_dir)(&repo.join("roms")) {
        return Ok(Layout::single(repo, Origin::Repository));
    }
    let app = env.os.app_dir();
    let data = env.data_dir.as_ref().ok_or("dossier de données de l'utilisateur introuvable")?.join(app);
    let config = env.config_dir.as_ref().map_or_else(|| data.clone(), |c| c.join(app));
    // Documents inconnu : repli sur le dossier de données
    let docs = env.documents_dir.as_ref().map_or_else(|| data.clone(), |d| d.join("Rusty CPC"));
    // ROMs dans les documents, où l'utilisateur les trouve (les dossiers de données sont cachés),
    // sauf si l'ancien dossier de la version 0.1.0 en contient déjà
    let data = if (env.has_roms)(&data.join("roms")) { data } else { docs.clone() };
    Ok(Layout { config, data, docs, origin: Origin::System })
}

/// Emplacements de cette exécution.
pub fn detect(media_arg: Option<PathBuf>) -> Result<Layout, String> {
    let is_dir = |p: &Path| p.is_dir();
    let has_roms = |p: &Path| {
        std::fs::read_dir(p).is_ok_and(|d| {
            d.flatten().any(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("rom")))
        })
    };
    layout(&Env {
        os: Os::current(),
        media_arg,
        media_var: std::env::var_os("RUSTY_CPC_MEDIA").filter(|v| !v.is_empty()).map(PathBuf::from),
        exe_dir: std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)),
        cwd: std::env::current_dir().unwrap_or_default(),
        config_dir: dirs::config_dir(),
        data_dir: dirs::data_dir(),
        documents_dir: dirs::document_dir(),
        is_dir: &is_dir,
        has_roms: &has_roms,
    })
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

    const NONE: &dyn Fn(&Path) -> bool = &|_: &Path| false;

    fn env<'a>(os: Os, is_dir: &'a dyn Fn(&Path) -> bool) -> Env<'a> {
        let (config, data, docs) = match os {
            Os::Linux => ("/home/u/.config", "/home/u/.local/share", "/home/u/Documents"),
            Os::Windows => (r"C:\Users\u\AppData\Roaming", r"C:\Users\u\AppData\Roaming", r"C:\Users\u\Documents"),
            Os::Mac => ("/Users/u/Library/Application Support", "/Users/u/Library/Application Support", "/Users/u/Documents"),
        };
        Env {
            os,
            media_arg: None,
            media_var: None,
            exe_dir: Some("/opt/rusty".into()),
            cwd: "/home/u/jeux".into(),
            config_dir: Some(config.into()),
            data_dir: Some(data.into()),
            documents_dir: Some(docs.into()),
            is_dir,
            has_roms: NONE,
        }
    }

    /// Vérifie : CD-DSK-013, SP-APP-001
    #[test]
    fn system_layouts() {
        let none = |_: &Path| false;
        let l = layout(&env(Os::Linux, &none)).unwrap();
        assert_eq!(l.origin, Origin::System);
        assert_eq!(l.config, Path::new("/home/u/.config/rusty-cpc"));
        assert_eq!(l.roms(), Path::new("/home/u/Documents/Rusty CPC/roms"));
        assert_eq!(l.docs, Path::new("/home/u/Documents/Rusty CPC"));
        let old = |p: &Path| p == Path::new("/home/u/.local/share/rusty-cpc/roms");
        let mut e = env(Os::Linux, &none);
        e.has_roms = &old;
        assert_eq!(layout(&e).unwrap().roms(), Path::new("/home/u/.local/share/rusty-cpc/roms"));

        let l = layout(&env(Os::Windows, &none)).unwrap();
        assert_eq!(l.config, Path::new(r"C:\Users\u\AppData\Roaming").join("Rusty CPC"));
        assert_eq!(l.docs, Path::new(r"C:\Users\u\Documents").join("Rusty CPC"));
        assert_eq!(l.data, l.docs, "ROMs dans Documents\\Rusty CPC");
        let appdata = Path::new(r"C:\Users\u\AppData\Roaming").join("Rusty CPC");
        let old = |p: &Path| p == appdata.join("roms");
        let mut e = env(Os::Windows, &none);
        e.has_roms = &old;
        assert_eq!(layout(&e).unwrap().data, appdata, "ROMs de la 0.1.0 dans %APPDATA%");

        // macOS : ROMs dans les documents, visibles dans le Finder
        let l = layout(&env(Os::Mac, &none)).unwrap();
        assert_eq!(l.config, Path::new("/Users/u/Library/Application Support/Rusty CPC"));
        assert_eq!(l.roms(), Path::new("/Users/u/Documents/Rusty CPC/roms"));
        assert_eq!(l.docs, Path::new("/Users/u/Documents/Rusty CPC"));
        // … sauf si l'ancien dossier de la version 0.1.0 contient déjà des ROMs
        let old = |p: &Path| p == Path::new("/Users/u/Library/Application Support/Rusty CPC/roms");
        let mut e = env(Os::Mac, &none);
        e.has_roms = &old;
        assert_eq!(layout(&e).unwrap().roms(), Path::new("/Users/u/Library/Application Support/Rusty CPC/roms"));
        // sans Documents : Application Support
        let mut e = env(Os::Mac, &none);
        e.documents_dir = None;
        assert_eq!(layout(&e).unwrap().roms(), Path::new("/Users/u/Library/Application Support/Rusty CPC/roms"));

        // Documents inconnu (XDG_DOCUMENTS_DIR absent) : dossier de données
        let mut e = env(Os::Linux, &none);
        e.documents_dir = None;
        let l = layout(&e).unwrap();
        assert_eq!(l.docs, l.data);
        // aucun dossier de données : erreur
        e.data_dir = None;
        assert!(layout(&e).is_err());
    }

    /// Vérifie : CD-DSK-013, SP-APP-002
    #[test]
    fn layout_priority() {
        let all = |_: &Path| true;
        let mut e = env(Os::Linux, &all);
        e.media_arg = Some("/arg".into());
        e.media_var = Some("/var".into());
        assert_eq!(layout(&e).unwrap(), Layout::single("/arg".into(), Origin::Argument));
        e.media_arg = None;
        assert_eq!(layout(&e).unwrap(), Layout::single("/var".into(), Origin::Variable));
        e.media_var = None;
        assert_eq!(layout(&e).unwrap(), Layout::single("/opt/rusty/media".into(), Origin::Portable));

        let repo = |p: &Path| p == Path::new("/home/u/jeux/media/roms");
        let e = env(Os::Linux, &repo);
        assert_eq!(layout(&e).unwrap(), Layout::single("/home/u/jeux/media".into(), Origin::Repository));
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
