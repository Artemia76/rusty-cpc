//! Accès aux fichiers par schéma (`sd:/…`, `file:/…`, plus tard `http://…`).
//! Conception : docs/cycle-en-v/04-conception/hyperviseur.md (CD-VFS).

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use cpc_formats::zip::{self, Zip};
use cpc_formats::FormatError;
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
    // lecteur Windows (`file:C:/a` → `file:C:/`, qui est sa propre racine)
    let drive = |s: &str| s.len() == 2 && s.ends_with(':');
    if drive(p) {
        return format!("{scheme}:{p}/");
    }
    if drive(up) {
        return format!("{scheme}:{up}/");
    }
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

/// Vrai si le nom finit par `.zip` (sans la casse).
fn is_archive(name: &str) -> bool {
    name.len() > 4 && name.as_bytes()[name.len() - 4..].eq_ignore_ascii_case(b".zip")
}

/// Sépare une archive et le chemin dans l'archive (`…/jeu.zip/a.dsk` → (`…/jeu.zip`, `a.dsk`)) ;
/// le chemin interne est vide pour l'archive elle-même. CD-VFS-004.
pub fn zip_split(path: &str) -> Option<(&str, &str)> {
    let ends = path.match_indices('/').map(|(i, _)| i).chain(core::iter::once(path.len()));
    ends.filter(|&i| i > 0).find(|&i| is_archive(path[..i].rsplit(['/', ':']).next().unwrap_or_default())).map(|i| (&path[..i], path[i..].trim_start_matches('/')))
}

fn zip_error(e: FormatError) -> FsError {
    FsError::Io(match e {
        FormatError::Unsupported(zip::ENCRYPTED) => "archive ZIP chiffree".into(),
        FormatError::Unsupported(64) => "archive ZIP64 non prise en charge".into(),
        FormatError::Unsupported(m) => format!("methode ZIP {m} non prise en charge"),
        e => format!("archive ZIP : {e:?}"),
    })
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

/// Deux noms de fichiers sont-ils les faces d'un même jeu ? CD-VFS-006.
fn same_game(a: &str, b: &str) -> bool {
    let a: Vec<char> = a.chars().map(|c| c.to_ascii_lowercase()).collect();
    let b: Vec<char> = b.chars().map(|c| c.to_ascii_lowercase()).collect();
    let pre = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    if pre == a.len() && pre == b.len() {
        return true;
    }
    let max_suf = a.len().min(b.len()) - pre;
    let suf = a.iter().rev().zip(b.iter().rev()).take(max_suf).take_while(|(x, y)| x == y).count();
    pre >= 3 && (1..=3).contains(&(a.len() - pre - suf)) && (1..=3).contains(&(b.len() - pre - suf))
}

/// Face suivante d'un même jeu parmi `names` (le nom courant compris), en boucle. CD-VFS-006.
pub fn next_side(names: &[String], current: &str) -> Option<String> {
    let mut sides: Vec<&String> = names.iter().filter(|n| same_game(n, current)).collect();
    sides.sort_by_key(|n| n.to_ascii_lowercase());
    sides.dedup();
    if sides.len() < 2 {
        return None;
    }
    let i = sides.iter().position(|n| n.as_str() == current).unwrap_or(sides.len() - 1);
    Some(sides[(i + 1) % sides.len()].clone())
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

    fn read_raw(&mut self, path: &str) -> Result<Vec<u8>, FsError> {
        let (fs, p) = self.fs(path)?;
        fs.read(&p)
    }

    fn write_raw(&mut self, path: &str, data: &[u8]) -> Result<(), FsError> {
        let (fs, p) = self.fs(path)?;
        fs.write(&p, data)
    }

    /// Lecture ; un chemin dans une archive extrait l'entrée. CD-VFS-004.
    pub fn read(&mut self, path: &str) -> Result<Vec<u8>, FsError> {
        match zip_split(path) {
            Some((archive, inner)) if !inner.is_empty() => {
                let data = self.read_raw(archive)?;
                let z = Zip::parse(&data).map_err(zip_error)?;
                let e = z.find(inner).filter(|e| !e.is_dir()).ok_or(FsError::NotFound)?;
                z.extract(e).map_err(zip_error)
            }
            _ => self.read_raw(path),
        }
    }

    /// Écriture ; un chemin dans une archive réécrit l'archive. CD-VFS-004.
    pub fn write(&mut self, path: &str, data: &[u8]) -> Result<(), FsError> {
        match zip_split(path) {
            Some((archive, inner)) if !inner.is_empty() => {
                let old = self.read_raw(archive)?;
                let new = Zip::parse(&old).and_then(|z| z.replace(inner, data)).map_err(zip_error)?;
                self.write_raw(archive, &new)
            }
            _ => self.write_raw(path, data),
        }
    }

    /// Contenu d'un dossier ; une archive se liste comme un dossier. CD-VFS-004.
    pub fn list(&mut self, path: &str) -> Result<Vec<DirEntry>, FsError> {
        let Some((archive, inner)) = zip_split(path) else {
            let (fs, p) = self.fs(path)?;
            return fs.list(&p);
        };
        let data = self.read_raw(archive)?;
        let z = Zip::parse(&data).map_err(zip_error)?;
        let inner = inner.trim_end_matches('/');
        let prefix = if inner.is_empty() { String::new() } else { format!("{inner}/") };
        let mut out: Vec<DirEntry> = Vec::new();
        let mut found = inner.is_empty();
        for e in &z.entries {
            let Some(rest) = e.name.strip_prefix(prefix.as_str()) else { continue };
            found = true;
            let (name, is_dir) = match rest.split_once('/') {
                Some((n, _)) => (n, true),
                None => (rest, false),
            };
            if !name.is_empty() && !out.iter().any(|d| d.name == name) {
                out.push(DirEntry { name: name.into(), is_dir, size: if is_dir { 0 } else { e.size as u64 } });
            }
        }
        if found {
            Ok(out)
        } else {
            Err(FsError::NotFound)
        }
    }

    /// Une archive donne le chemin de sa première entrée du type (noms triés sans la casse) ;
    /// un autre chemin est rendu tel quel. CD-VFS-005.
    pub fn resolve(&mut self, path: &str, kind: Kind) -> Result<String, FsError> {
        match zip_split(path) {
            Some((archive, "")) => {
                let data = self.read_raw(archive)?;
                let z = Zip::parse(&data).map_err(zip_error)?;
                let mut names: Vec<&str> =
                    z.entries.iter().filter(|e| !e.is_dir() && kind.accepts(&e.name)).map(|e| e.name.as_str()).collect();
                names.sort_by_key(|n| n.to_ascii_lowercase());
                names.first().map(|n| join(archive, n)).ok_or(FsError::NotFound)
            }
            _ => Ok(path.into()),
        }
    }

    /// Liste du navigateur : dossiers puis fichiers du type, triés sans la casse. CD-VFS-002.
    pub fn browse(&mut self, dir: &str, kind: Kind) -> Result<Vec<DirEntry>, FsError> {
        let mut v: Vec<DirEntry> = self
            .list(dir)?
            .into_iter()
            .filter(|e| !e.name.starts_with('.'))
            .filter_map(|mut e| {
                // archive : un dossier, sauf dans une autre archive
                if is_archive(&e.name) && !e.is_dir {
                    e.is_dir = zip_split(dir).is_none();
                    return e.is_dir.then_some(e);
                }
                (e.is_dir || kind.accepts(&e.name)).then_some(e)
            })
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
        assert_eq!(parent("file:C:/Users/u"), "file:C:/Users");
        assert_eq!(parent("file:C:/Users"), "file:C:/");
        assert_eq!(parent("file:C:/"), "file:C:/");
        assert_eq!(join("sd:/rusty-cpc", "roms"), "sd:/rusty-cpc/roms");
        assert_eq!(join("sd:/", "x"), "sd:/x");
        assert_eq!(file_name("sd:/rusty-cpc/disks/Sorcery.dsk"), "Sorcery.dsk");
        assert_eq!(Kind::Tape.home(), "sd:/rusty-cpc/tapes");
    }

    fn zip_fs() -> Vec<Box<dyn FileSystem>> {
        let game = zip::create(&[("Jeu (Disk 1).dsk", b"DSK1"), ("Jeu (Disk 2).DSK", b"DSK2"), ("lisez-moi.txt", b"txt")]);
        let nested = zip::create(&[("docs/a.txt", b"a"), ("cassettes/b.cdt", b"CDT"), ("Autre.ZIP", b"PK")]);
        let fs = MemFs::new("sd")
            .with("/rusty-cpc/disks/Jeu.zip", &game)
            .with("/rusty-cpc/disks/abime.zip", b"pas une archive")
            .with("/rusty-cpc/tapes/Pack.ZIP", &nested);
        vec![Box::new(fs)]
    }

    /// Vérifie : CD-VFS-004
    #[test]
    fn vfs_zip_paths() {
        assert_eq!(zip_split("sd:/d/Jeu.zip/a.dsk"), Some(("sd:/d/Jeu.zip", "a.dsk")));
        assert_eq!(zip_split("sd:/d/P.ZIP/x/b.cdt"), Some(("sd:/d/P.ZIP", "x/b.cdt")));
        assert_eq!(zip_split("sd:/d/Jeu.zip"), Some(("sd:/d/Jeu.zip", "")));
        assert_eq!(zip_split("sd:/d/zip/a.dsk"), None);
        assert_eq!(zip_split("sd:/d/.zip"), None);
        assert_eq!(parent("sd:/d/Jeu.zip/a.dsk"), "sd:/d/Jeu.zip");
        assert_eq!(parent("sd:/d/Jeu.zip"), "sd:/d");
        let mut fss = zip_fs();
        let mut vfs = Vfs { fss: &mut fss };
        assert_eq!(vfs.read("sd:/rusty-cpc/disks/Jeu.zip/Jeu (Disk 2).DSK").unwrap(), b"DSK2");
        assert_eq!(vfs.read("sd:/rusty-cpc/tapes/Pack.ZIP/cassettes/b.cdt").unwrap(), b"CDT");
        assert_eq!(vfs.read("sd:/rusty-cpc/disks/Jeu.zip/absent.dsk"), Err(FsError::NotFound));
        assert!(matches!(vfs.read("sd:/rusty-cpc/disks/abime.zip/a.dsk"), Err(FsError::Io(_))));
        assert_eq!(vfs.read("sd:/rusty-cpc/disks/Jeu.zip").unwrap()[..2], *b"PK", "l'archive elle-même");
        let l = |vfs: &mut Vfs, p: &str| {
            vfs.list(p).unwrap().into_iter().map(|e| (e.name, e.is_dir)).collect::<Vec<_>>()
        };
        assert_eq!(
            l(&mut vfs, "sd:/rusty-cpc/tapes/Pack.ZIP"),
            [("docs".into(), true), ("cassettes".into(), true), ("Autre.ZIP".into(), false)]
        );
        assert_eq!(l(&mut vfs, "sd:/rusty-cpc/tapes/Pack.ZIP/cassettes/"), [("b.cdt".into(), false)]);
        assert_eq!(vfs.list("sd:/rusty-cpc/tapes/Pack.ZIP/absent"), Err(FsError::NotFound));
        // réécriture d'une entrée : les autres restent
        vfs.write("sd:/rusty-cpc/disks/Jeu.zip/Jeu (Disk 1).dsk", b"MODIFIE").unwrap();
        assert_eq!(vfs.read("sd:/rusty-cpc/disks/Jeu.zip/Jeu (Disk 1).dsk").unwrap(), b"MODIFIE");
        assert_eq!(vfs.read("sd:/rusty-cpc/disks/Jeu.zip/lisez-moi.txt").unwrap(), b"txt");
        assert!(vfs.write("sd:/rusty-cpc/disks/abime.zip/a.dsk", b"x").is_err(), "archive illisible : intacte");
        assert_eq!(vfs.read("sd:/rusty-cpc/disks/abime.zip").unwrap(), b"pas une archive");
    }

    /// Vérifie : CD-VFS-004
    #[test]
    fn vfs_zip_browse() {
        let mut fss = zip_fs();
        let mut vfs = Vfs { fss: &mut fss };
        let b = |vfs: &mut Vfs, p: &str, k: Kind| {
            vfs.browse(p, k).unwrap().into_iter().map(|e| (e.name, e.is_dir)).collect::<Vec<_>>()
        };
        assert_eq!(
            b(&mut vfs, "sd:/rusty-cpc/disks", Kind::Disk),
            [("abime.zip".into(), true), ("Jeu.zip".into(), true)],
            "archives vues comme des dossiers, quel que soit leur contenu"
        );
        assert_eq!(
            b(&mut vfs, "sd:/rusty-cpc/disks/Jeu.zip", Kind::Disk),
            [("Jeu (Disk 1).dsk".into(), false), ("Jeu (Disk 2).DSK".into(), false)]
        );
        assert_eq!(
            b(&mut vfs, "sd:/rusty-cpc/tapes/Pack.ZIP", Kind::Tape),
            [("cassettes".into(), true), ("docs".into(), true)],
            "pas d'archive dans une archive"
        );
    }

    /// Vérifie : CD-VFS-005
    #[test]
    fn vfs_zip_resolve() {
        let mut fss = zip_fs();
        let mut vfs = Vfs { fss: &mut fss };
        assert_eq!(vfs.resolve("sd:/rusty-cpc/disks/Jeu.zip", Kind::Disk).unwrap(), "sd:/rusty-cpc/disks/Jeu.zip/Jeu (Disk 1).dsk");
        assert_eq!(vfs.resolve("sd:/rusty-cpc/tapes/Pack.ZIP", Kind::Tape).unwrap(), "sd:/rusty-cpc/tapes/Pack.ZIP/cassettes/b.cdt");
        assert_eq!(vfs.resolve("sd:/rusty-cpc/tapes/Pack.ZIP", Kind::Snapshot), Err(FsError::NotFound));
        assert_eq!(vfs.resolve("sd:/rusty-cpc/disks/a.dsk", Kind::Disk).unwrap(), "sd:/rusty-cpc/disks/a.dsk");
    }

    /// Vérifie : CD-VFS-006
    #[test]
    fn disk_sides() {
        let v = |l: &[&str]| l.iter().map(|s| String::from(*s)).collect::<Vec<_>>();
        let pdt = v(&[
            "Le Passager Du Temps (F) (Face B) (1987) [Original].dsk",
            "Le Passager Du Temps (F) (Face A) (1987) [Original].dsk",
            "Sorcery.dsk",
        ]);
        assert_eq!(next_side(&pdt, &pdt[1]).as_deref(), Some(pdt[0].as_str()), "A → B");
        assert_eq!(next_side(&pdt, &pdt[0]).as_deref(), Some(pdt[1].as_str()), "B → A");
        assert_eq!(next_side(&pdt, "Sorcery.dsk"), None, "pas de voisin");
        let chip = v(&["Chip (Disk 1 of 3).dsk", "Chip (Disk 3 of 3).dsk", "Chip (Disk 2 of 3).DSK", "Chuckie.dsk"]);
        assert_eq!(next_side(&chip, "Chip (Disk 1 of 3).dsk").as_deref(), Some("Chip (Disk 2 of 3).DSK"));
        assert_eq!(next_side(&chip, "Chip (Disk 2 of 3).DSK").as_deref(), Some("Chip (Disk 3 of 3).dsk"));
        assert_eq!(next_side(&chip, "Chip (Disk 3 of 3).dsk").as_deref(), Some("Chip (Disk 1 of 3).dsk"), "en boucle");
        assert_eq!(next_side(&v(&["jeu_a.dsk", "jeu_b.dsk"]), "jeu_b.dsk").as_deref(), Some("jeu_a.dsk"));
        assert_eq!(next_side(&v(&["Ant.dsk", "Bat.dsk"]), "Ant.dsk"), None, "début commun trop court");
        assert_eq!(next_side(&v(&["Barbarian.dsk", "Barbarian II.dsk"]), "Barbarian.dsk"), None, "suite, pas une face");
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
