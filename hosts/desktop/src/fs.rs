//! Systèmes de fichiers du PC : `sd:` = dossier `media/` monté en `/rusty-cpc`, `file:` = chemins
//! absolus de l'hôte. CD-VFS-003.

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

fn write_file(p: &Path, data: &[u8]) -> Result<(), FsError> {
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir).map_err(io)?;
    }
    std::fs::write(p, data).map_err(io)
}

/// `sd:/rusty-cpc/…` → `<media>/…` ; la racine `sd:/` ne contient que `rusty-cpc`.
pub struct SdFs {
    pub media: PathBuf,
}

impl SdFs {
    fn host(&self, path: &str) -> Result<PathBuf, FsError> {
        let rest = path.strip_prefix("/rusty-cpc").ok_or(FsError::NotFound)?;
        if !(rest.is_empty() || rest.starts_with('/')) || rest.split('/').any(|c| c == "..") {
            return Err(FsError::NotFound);
        }
        Ok(self.media.join(rest.trim_start_matches('/')))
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
        list_dir(&self.host(path)?)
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

    /// Vérifie : CD-VFS-003
    #[test]
    fn desktop_fs() {
        let root = std::env::temp_dir().join(format!("rusty-cpc-fs-{}", std::process::id()));
        let mut sd = SdFs { media: root.clone() };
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
        assert!(url.starts_with("file:/"));
        assert_eq!(HostFs.read(url.strip_prefix("file:").unwrap()).unwrap(), b"abc");
        std::fs::remove_dir_all(&root).unwrap();
    }
}
