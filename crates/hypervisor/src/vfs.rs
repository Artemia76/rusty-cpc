//! Accès aux fichiers par schéma (`sd:/…`, `file:/…`, plus tard `http://…`).
//! Conception : docs/cycle-en-v/04-conception/hyperviseur.md (CD-VFS).

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use platform_api::{DirEntry, FileSystem, FsError};

/// Racine des fichiers de Rusty CPC.
pub const ROOT: &str = "sd:/rusty-cpc";

/// Sépare `schéma:chemin` ; sans schéma, `sd`. CD-VFS-001.
pub fn split(path: &str) -> (&str, &str) {
    match path.find(':') {
        Some(i) if i > 0 && path[..i].chars().all(|c| c.is_ascii_alphanumeric()) => (&path[..i], &path[i + 1..]),
        _ => ("sd", path),
    }
}

/// Dossier parent (`sd:/a/b` → `sd:/a`, `sd:/a` → `sd:/`). CD-VFS-001.
pub fn parent(path: &str) -> String {
    let (scheme, p) = split(path);
    let p = p.trim_end_matches('/');
    let up = match p.rfind('/') {
        Some(0) | None => "/",
        Some(i) => &p[..i],
    };
    format!("{scheme}:{up}")
}

/// Jonction d'un dossier et d'un nom. CD-VFS-001.
pub fn join(dir: &str, name: &str) -> String {
    if dir.ends_with('/') {
        format!("{dir}{name}")
    } else {
        format!("{dir}/{name}")
    }
}

/// Dernier élément d'un chemin.
pub fn file_name(path: &str) -> &str {
    let p = split(path).1.trim_end_matches('/');
    p.rsplit('/').next().unwrap_or(p)
}

/// Types de fichiers du navigateur. CD-VFS-002.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Disk,
    Tape,
    Cartridge,
    Snapshot,
    Rom,
}

impl Kind {
    pub fn extensions(self) -> &'static [&'static str] {
        match self {
            Kind::Disk => &["dsk"],
            Kind::Tape => &["cdt", "tzx"],
            Kind::Cartridge => &["cpr", "bin"],
            Kind::Snapshot => &["sna"],
            Kind::Rom => &["rom"],
        }
    }

    /// Dossier de départ du navigateur.
    pub fn home(self) -> String {
        let d = match self {
            Kind::Disk => "disks",
            Kind::Tape => "tapes",
            Kind::Cartridge => "cartridges",
            Kind::Snapshot => "snapshots",
            Kind::Rom => "roms",
        };
        join(ROOT, d)
    }

    pub fn accepts(self, name: &str) -> bool {
        name.rsplit_once('.')
            .is_some_and(|(_, e)| self.extensions().iter().any(|x| x.eq_ignore_ascii_case(e)))
    }
}

/// Les systèmes de fichiers montés par la plate-forme.
pub struct Vfs<'a> {
    pub fss: &'a mut Vec<Box<dyn FileSystem>>,
}

impl Vfs<'_> {
    fn fs(&mut self, path: &str) -> Result<(&mut Box<dyn FileSystem>, String), FsError> {
        let (scheme, p) = split(path);
        let p = String::from(p);
        let fs = self.fss.iter_mut().find(|f| f.scheme() == scheme).ok_or(FsError::Unsupported)?;
        Ok((fs, p))
    }

    pub fn read(&mut self, path: &str) -> Result<Vec<u8>, FsError> {
        let (fs, p) = self.fs(path)?;
        fs.read(&p)
    }

    pub fn write(&mut self, path: &str, data: &[u8]) -> Result<(), FsError> {
        let (fs, p) = self.fs(path)?;
        fs.write(&p, data)
    }

    pub fn list(&mut self, path: &str) -> Result<Vec<DirEntry>, FsError> {
        let (fs, p) = self.fs(path)?;
        fs.list(&p)
    }

    /// Liste du navigateur : dossiers puis fichiers du type, triés sans la casse. CD-VFS-002.
    pub fn browse(&mut self, dir: &str, kind: Kind) -> Result<Vec<DirEntry>, FsError> {
        let mut v: Vec<DirEntry> = self
            .list(dir)?
            .into_iter()
            .filter(|e| !e.name.starts_with('.') && (e.is_dir || kind.accepts(&e.name)))
            .collect();
        v.sort_by(|a, b| {
            b.is_dir.cmp(&a.is_dir).then_with(|| {
                a.name.chars().map(|c| c.to_ascii_lowercase()).cmp(b.name.chars().map(|c| c.to_ascii_lowercase()))
            })
        });
        Ok(v)
    }
}

/// Système de fichiers en mémoire (tests et plates-formes sans stockage).
#[derive(Default)]
pub struct MemFs {
    pub scheme: String,
    pub files: Vec<(String, Vec<u8>)>,
}

impl MemFs {
    pub fn new(scheme: &str) -> Self {
        MemFs { scheme: scheme.into(), files: Vec::new() }
    }

    pub fn with(mut self, path: &str, data: &[u8]) -> Self {
        self.files.push((path.into(), data.into()));
        self
    }
}

impl FileSystem for MemFs {
    fn scheme(&self) -> &str {
        &self.scheme
    }

    fn list(&mut self, path: &str) -> Result<Vec<DirEntry>, FsError> {
        let dir = if path.ends_with('/') { String::from(path) } else { format!("{path}/") };
        let mut out: Vec<DirEntry> = Vec::new();
        for (p, d) in &self.files {
            let Some(rest) = p.strip_prefix(dir.as_str()) else { continue };
            let (name, is_dir) = match rest.split_once('/') {
                Some((n, _)) => (n, true),
                None => (rest, false),
            };
            if !out.iter().any(|e| e.name == name) {
                out.push(DirEntry { name: name.into(), is_dir, size: if is_dir { 0 } else { d.len() as u64 } });
            }
        }
        if out.is_empty() && !self.files.iter().any(|(p, _)| p.starts_with(dir.as_str())) && dir != "/" {
            return Err(FsError::NotFound);
        }
        Ok(out)
    }

    fn read(&mut self, path: &str) -> Result<Vec<u8>, FsError> {
        self.files.iter().find(|(p, _)| p == path).map(|(_, d)| d.clone()).ok_or(FsError::NotFound)
    }

    fn write(&mut self, path: &str, data: &[u8]) -> Result<(), FsError> {
        match self.files.iter_mut().find(|(p, _)| p == path) {
            Some(f) => f.1 = data.into(),
            None => self.files.push((path.into(), data.into())),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    /// Vérifie : CD-VFS-001
    #[test]
    fn paths() {
        assert_eq!(split("sd:/rusty-cpc/a.dsk"), ("sd", "/rusty-cpc/a.dsk"));
        assert_eq!(split("file:/tmp/x"), ("file", "/tmp/x"));
        assert_eq!(split("/sans/schema"), ("sd", "/sans/schema"));
        assert_eq!(parent("sd:/rusty-cpc/disks"), "sd:/rusty-cpc");
        assert_eq!(parent("sd:/rusty-cpc/disks/"), "sd:/rusty-cpc");
        assert_eq!(parent("sd:/rusty-cpc"), "sd:/");
        assert_eq!(parent("sd:/"), "sd:/");
        assert_eq!(join("sd:/rusty-cpc", "roms"), "sd:/rusty-cpc/roms");
        assert_eq!(join("sd:/", "x"), "sd:/x");
        assert_eq!(file_name("sd:/rusty-cpc/disks/Sorcery.dsk"), "Sorcery.dsk");
        assert_eq!(Kind::Tape.home(), "sd:/rusty-cpc/tapes");
    }

    /// Vérifie : CD-VFS-002
    #[test]
    fn listing_filter_sort() {
        let fs = MemFs::new("sd")
            .with("/rusty-cpc/disks/zorro.DSK", &[1])
            .with("/rusty-cpc/disks/Alpha.dsk", &[1, 2])
            .with("/rusty-cpc/disks/notes.txt", &[])
            .with("/rusty-cpc/disks/.cache", &[])
            .with("/rusty-cpc/disks/jeux/b.dsk", &[])
            .with("/rusty-cpc/disks/Arcade/c.dsk", &[]);
        let mut fss: Vec<Box<dyn FileSystem>> = vec![Box::new(fs)];
        let mut vfs = Vfs { fss: &mut fss };
        let names: Vec<_> =
            vfs.browse("sd:/rusty-cpc/disks", Kind::Disk).unwrap().into_iter().map(|e| (e.name, e.is_dir)).collect();
        assert_eq!(
            names,
            vec![("Arcade".into(), true), ("jeux".into(), true), ("Alpha.dsk".into(), false), ("zorro.DSK".into(), false)]
        );
        assert_eq!(vfs.browse("http:/x", Kind::Disk), Err(FsError::Unsupported));
        assert_eq!(vfs.list("sd:/absent"), Err(FsError::NotFound));
        vfs.write("sd:/rusty-cpc/config.ini", b"x").unwrap();
        assert_eq!(vfs.read("/rusty-cpc/config.ini").unwrap(), b"x");
    }
}
