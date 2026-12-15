//! Emplacements des fichiers de l'utilisateur selon le système (SP-APP-001, SP-APP-002).
//! Conception : docs/cycle-en-v/04-conception/clavier-desktop.md (CD-DSK-013, CD-DSK-015).

pub use host_common::layout::{first_run, Layout, Origin};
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

/// Choix des emplacements. CD-DSK-013.
pub fn layout(env: &Env) -> Result<Layout, &'static str> {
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
pub fn detect(media_arg: Option<PathBuf>) -> Result<Layout, &'static str> {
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

/// Chemin montré dans le menu : `~` pour le dossier personnel (Linux, macOS), caractères hors
/// ASCII remplacés par `?` (police du CPC). CD-DSK-022.
pub fn shown(os: Os, p: &Path, home: Option<&Path>) -> String {
    let s = match (os, home.and_then(|h| p.strip_prefix(h).ok())) {
        (Os::Linux | Os::Mac, Some(rest)) if rest.as_os_str().is_empty() => "~".into(),
        (Os::Linux | Os::Mac, Some(rest)) => format!("~/{}", rest.display()),
        _ => p.display().to_string(),
    };
    s.chars().map(|c| if c.is_ascii() && !c.is_ascii_control() { c } else { '?' }).collect()
}

/// Chemin VFS `file:` d'un dossier de l'hôte, séparé par `/` même sous Windows pour que le
/// navigateur sache remonter. CD-DSK-022.
pub fn folder_url(os: Os, p: &Path) -> String {
    let s = p.display().to_string();
    format!("file:{}", if os == Os::Windows { s.replace('\\', "/") } else { s })
}

/// Raccourcis du navigateur de fichiers : dossier personnel et Téléchargements, s'ils existent
/// (libellé français, chemin VFS). CD-DSK-022.
pub fn places(os: Os, home: Option<PathBuf>, downloads: Option<PathBuf>, is_dir: &dyn Fn(&Path) -> bool) -> Vec<(&'static str, String)> {
    let mut v = Vec::new();
    for (label, dir) in [("Dossier personnel", home.clone()), ("Telechargements", downloads)] {
        match dir {
            Some(d) if is_dir(&d) && (label == "Dossier personnel" || Some(&d) != home.as_ref()) => {
                v.push((label, folder_url(os, &d)))
            }
            _ => {}
        }
    }
    v
}

/// Ouvre un dossier dans le gestionnaire de fichiers du système (Explorateur, Finder,
/// `xdg-open`) ; faux si le programme ne se lance pas. CD-DSK-022.
pub fn open_folder(p: &Path) -> bool {
    let prog = match Os::current() {
        Os::Windows => "explorer",
        Os::Mac => "open",
        Os::Linux => "xdg-open",
    };
    match std::process::Command::new(prog).arg(p).spawn() {
        Ok(mut child) => {
            // attendu à part : pas de processus zombie, pas d'attente dans la boucle
            std::thread::spawn(move || {
                let _ = child.wait();
            });
            true
        }
        Err(_) => false,
    }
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

    /// Vérifie : CD-DSK-022
    #[test]
    fn media_folder_shown() {
        let home = Path::new("/home/u");
        assert_eq!(shown(Os::Linux, Path::new("/home/u/Documents/Rusty CPC"), Some(home)), "~/Documents/Rusty CPC");
        assert_eq!(shown(Os::Mac, Path::new("/home/u"), Some(home)), "~");
        assert_eq!(shown(Os::Linux, Path::new("/srv/cpc"), Some(home)), "/srv/cpc");
        assert_eq!(shown(Os::Linux, Path::new("/home/u/Bureau/Médias"), Some(home)), "~/Bureau/M?dias");
        assert_eq!(shown(Os::Windows, Path::new("/home/u/x"), Some(home)), "/home/u/x");
    }

    /// Vérifie : CD-DSK-022
    #[test]
    fn browser_places() {
        let all = |_: &Path| true;
        let p = places(Os::Linux, Some("/home/u".into()), Some("/home/u/Downloads".into()), &all);
        assert_eq!(p, [("Dossier personnel", "file:/home/u".to_string()), ("Telechargements", "file:/home/u/Downloads".to_string())]);
        // Téléchargements absent ou confondu avec le dossier personnel : une seule entrée
        let p = places(Os::Linux, Some("/home/u".into()), Some("/home/u".into()), &all);
        assert_eq!(p.len(), 1);
        assert!(places(Os::Linux, Some("/home/u".into()), None, NONE).is_empty());
        assert_eq!(folder_url(Os::Windows, Path::new(r"C:\Users\u")), "file:C:/Users/u");
    }
}
