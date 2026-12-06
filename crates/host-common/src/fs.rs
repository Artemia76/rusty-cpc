//! Systèmes de fichiers du PC : `sd:` = dossiers de l'utilisateur montés en `/rusty-cpc` (CD-DSK-014),
//! `file:` = chemins absolus de l'hôte. CD-VFS-003, CD-HCO-001.

use crate::layout::Layout;
use platform_api::{DirEntry, FileSystem, FsError};
use std::path::{Path, PathBuf};

fn io(e: std::io::Error) -> FsError {
    match e.kind() {
        std::io::ErrorKind::NotFound => FsError::NotFound,
        _ => FsError::Io(e.to_string()),
    }
}

fn list_dir(dir: &Path) -> Result<Vec<DirEntry>, FsError> {
    Ok(std::fs::read_dir(dir)
        .map_err(io)?
        .flatten()
        .map(|e| DirEntry {
            name: e.file_name().to_string_lossy().into_owned(),
            is_dir: e.path().is_dir(),
            size: e.metadata().map(|m| m.len()).unwrap_or(0),
        })
        .collect())
}

/// Écriture sûre : fichier temporaire vidé sur le support, puis renommé à la place de l'ancien.
/// Une coupure de courant laisse l'ancienne ou la nouvelle version. CD-HCO-002.
pub fn write_file(p: &Path, data: &[u8]) -> Result<(), FsError> {
    use std::io::Write;
    let dir = p.parent().filter(|d| !d.as_os_str().is_empty());
    if let Some(dir) = dir {
        std::fs::create_dir_all(dir).map_err(io)?;
    }
    let mut tmp = p.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let result = (|| {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, p)?;
        // le renommage lui-même est vidé sur le support (Unix ; sans objet sous Windows)
        #[cfg(unix)]
        if let Some(dir) = dir {
            std::fs::File::open(dir)?.sync_all()?;
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result.map_err(io)
}

/// `sd:/rusty-cpc/…` → dossiers de l'utilisateur ; la racine `sd:/` ne contient que `rusty-cpc`.
/// CD-VFS-003, CD-DSK-014.
pub struct SdFs {
    pub layout: Layout,
}

impl SdFs {
    fn host(&self, path: &str) -> Result<PathBuf, FsError> {
        let rest = path.strip_prefix("/rusty-cpc").ok_or(FsError::NotFound)?;
        if !(rest.is_empty() || rest.starts_with('/')) || rest.split('/').any(|c| c == "..") {
            return Err(FsError::NotFound);
        }
        let rest = rest.trim_start_matches('/');
        let first = rest.split('/').next().unwrap_or("");
        let root = match first {
            "config.ini" => &self.layout.config,
            "roms" => &self.layout.data,
            _ => &self.layout.docs,
        };
        Ok(root.join(rest))
    }
}

impl FileSystem for SdFs {
    fn scheme(&self) -> &str {
        "sd"
    }
    fn list(&mut self, path: &str) -> Result<Vec<DirEntry>, FsError> {
        if path.trim_end_matches('/').is_empty() {
            return Ok(vec![DirEntry { name: "rusty-cpc".into(), is_dir: true, size: 0 }]);
        }
        if path.trim_end_matches('/') != "/rusty-cpc" {
            return list_dir(&self.host(path)?);
        }
        // racine : documents, plus `roms` (données) et `config.ini` (configuration)
        let l = &self.layout;
        let mut out = list_dir(&l.docs).or_else(|e| if l.docs == l.data { Err(e) } else { Ok(Vec::new()) })?;
        let pick = |dir: &Path, name: &str| list_dir(dir).unwrap_or_default().into_iter().filter(|e| e.name == name).collect::<Vec<_>>();
        for e in pick(&l.data, "roms").into_iter().chain(pick(&l.config, "config.ini")) {
            if !out.iter().any(|o| o.name == e.name) {
                out.push(e);
            }
        }
        Ok(out)
    }
    fn read(&mut self, path: &str) -> Result<Vec<u8>, FsError> {
        std::fs::read(self.host(path)?).map_err(io)
    }
    fn write(&mut self, path: &str, data: &[u8]) -> Result<(), FsError> {
        write_file(&self.host(path)?, data)
    }
}

/// `file:/chemin/absolu` (fichiers donnés en ligne de commande).
pub struct HostFs;

impl FileSystem for HostFs {
    fn scheme(&self) -> &str {
        "file"
    }
    fn list(&mut self, path: &str) -> Result<Vec<DirEntry>, FsError> {
        list_dir(Path::new(path))
    }
    fn read(&mut self, path: &str) -> Result<Vec<u8>, FsError> {
        std::fs::read(path).map_err(io)
    }
    fn write(&mut self, path: &str, data: &[u8]) -> Result<(), FsError> {
        write_file(Path::new(path), data)
    }
}

/// Chemin VFS d'un fichier de la ligne de commande.
pub fn file_url(p: &Path) -> String {
    let abs = std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
    format!("file:{}", abs.display())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::Origin;

    /// Vérifie : CD-VFS-003
    #[test]
    fn desktop_fs() {
        let root = std::env::temp_dir().join(format!("rusty-cpc-fs-{}", std::process::id()));
        let mut sd = SdFs { layout: Layout::single(root.clone(), Origin::Argument) };
        sd.write("/rusty-cpc/snapshots/s.sna", b"abc").unwrap();
        assert_eq!(std::fs::read(root.join("snapshots/s.sna")).unwrap(), b"abc");
        assert_eq!(sd.read("/rusty-cpc/snapshots/s.sna").unwrap(), b"abc");
        let l = sd.list("/rusty-cpc").unwrap();
        assert!(l.iter().any(|e| e.name == "snapshots" && e.is_dir));
        assert_eq!(sd.list("/").unwrap()[0].name, "rusty-cpc");
        assert_eq!(sd.read("/ailleurs/x"), Err(FsError::NotFound));
        assert_eq!(sd.read("/rusty-cpc/../x"), Err(FsError::NotFound), "pas de sortie de media/");
        assert_eq!(sd.read("/rusty-cpcx"), Err(FsError::NotFound));
        let url = file_url(&root.join("snapshots/s.sna"));
        // chemin absolu de l'hôte : file:/… sous Unix, file:C:\… sous Windows
        assert!(std::path::Path::new(url.strip_prefix("file:").unwrap()).is_absolute(), "{url}");
        assert_eq!(HostFs.read(url.strip_prefix("file:").unwrap()).unwrap(), b"abc");
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// Vérifie : CD-HCO-002
    #[test]
    fn atomic_write() {
        let root = std::env::temp_dir().join(format!("rusty-cpc-atomic-{}", std::process::id()));
        let f = root.join("a/b/jeu.dsk");
        write_file(&f, b"premier").unwrap();
        write_file(&f, b"second").unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), b"second");
        let names: Vec<_> = std::fs::read_dir(root.join("a/b")).unwrap().flatten().map(|e| e.file_name()).collect();
        assert_eq!(names, ["jeu.dsk"], "aucun fichier temporaire laissé");
        // échec (le chemin est un dossier) : l'ancien contenu reste, pas de .tmp
        std::fs::create_dir_all(root.join("d")).unwrap();
        assert!(write_file(&root.join("d"), b"x").is_err());
        assert!(!root.join("d.tmp").exists());
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// Vérifie : CD-DSK-014
    #[test]
    fn sd_routing() {
        let root = std::env::temp_dir().join(format!("rusty-cpc-route-{}", std::process::id()));
        let layout = Layout { config: root.join("c"), data: root.join("d"), docs: root.join("p"), origin: Origin::System };
        let mut sd = SdFs { layout };
        sd.write("/rusty-cpc/config.ini", b"[machine]").unwrap();
        sd.write("/rusty-cpc/roms/cpc6128.rom", b"rom").unwrap();
        sd.write("/rusty-cpc/disks/jeu.dsk", b"dsk").unwrap();
        assert!(root.join("c/config.ini").is_file());
        assert!(root.join("d/roms/cpc6128.rom").is_file());
        assert!(root.join("p/disks/jeu.dsk").is_file());
        assert_eq!(sd.read("/rusty-cpc/roms/cpc6128.rom").unwrap(), b"rom");
        // la racine réunit les trois dossiers, sans doublon
        std::fs::create_dir_all(root.join("p/roms")).unwrap();
        let mut names: Vec<String> = sd.list("/rusty-cpc").unwrap().into_iter().map(|e| e.name).collect();
        names.sort();
        assert_eq!(names, ["config.ini", "disks", "roms"]);
        assert_eq!(sd.list("/rusty-cpc/roms").unwrap()[0].name, "cpc6128.rom");
        assert_eq!(sd.read("/rusty-cpc/roms/../../x"), Err(FsError::NotFound));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
