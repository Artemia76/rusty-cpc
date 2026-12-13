//! Ouverture d'un média donné sans option ou déposé sur la fenêtre (SP-APP-004).
//! Conception : docs/cycle-en-v/04-conception/clavier-desktop.md (CD-DSK-017, CD-DSK-018).

use crate::i18n::{trf, Ui};
use hypervisor::config::Config;
use hypervisor::menu::Command;
use hypervisor::vfs::{Kind, Vfs};

/// Types qu'on ouvre ainsi, dans l'ordre où on les cherche dans une archive.
const KINDS: [Kind; 4] = [Kind::Disk, Kind::Tape, Kind::Snapshot, Kind::Cartridge];

fn is_zip(url: &str) -> bool {
    url.len() >= 4 && url[url.len() - 4..].eq_ignore_ascii_case(".zip")
}

/// Type d'un média et chemin à charger (première entrée du type pour une archive) ; erreur dans la
/// langue `ui`. CD-DSK-017.
pub fn media_kind(vfs: &mut Vfs, url: &str, ui: Ui) -> Result<(Kind, String), String> {
    let name = url.rsplit(['/', '\\']).next().unwrap_or(url);
    if is_zip(url) {
        return KINDS
            .iter()
            .find_map(|&k| vfs.resolve(url, k).ok().map(|p| (k, p)))
            .ok_or_else(|| trf(ui, "{} : aucun media reconnu dans l'archive", &[name]));
    }
    KINDS
        .iter()
        .find(|k| k.accepts(name))
        .map(|&k| (k, url.to_string()))
        .ok_or_else(|| trf(ui, "{} : type de fichier inconnu (.dsk, .cdt, .tzx, .sna, .cpr ou .zip)", &[name]))
}

/// Place le média dans la configuration de démarrage ; renvoie le snapshot à restaurer. CD-DSK-017.
pub fn into_config(cfg: &mut Config, kind: Kind, path: String) -> Option<String> {
    match kind {
        Kind::Disk => cfg.disk_a = Some(path),
        Kind::Tape => cfg.tape = Some(path),
        Kind::Cartridge => plug_cartridge(cfg, path),
        Kind::Snapshot => return Some(path),
        Kind::Rom => cfg.rom = Some(path),
    }
    None
}

fn plug_cartridge(cfg: &mut Config, path: String) {
    cfg.cartridge = Some(path);
    if !cfg.model.profile().plus {
        cfg.model = cpc_core::machine::Model::Cpc6128Plus;
    }
}

/// Commandes de session pour un média déposé pendant l'émulation. CD-DSK-018.
pub fn commands(current: &Config, kind: Kind, path: String) -> Vec<Command> {
    match kind {
        Kind::Disk => vec![Command::InsertDisk(0, path)],
        Kind::Tape => vec![Command::InsertTape(path)],
        Kind::Snapshot => vec![Command::LoadSnapshot(path)],
        Kind::Cartridge | Kind::Rom => {
            let mut c = current.clone();
            if kind == Kind::Rom {
                c.rom = Some(path);
            } else {
                plug_cartridge(&mut c, path);
            }
            vec![Command::Config(Box::new(c)), Command::PowerOn]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs::{file_url, HostFs};
    use cpc_core::machine::Model;
    use platform_api::FileSystem;

    /// Vérifie : CD-DSK-017
    #[test]
    fn media_kind_by_extension() {
        let root = std::env::temp_dir().join(format!("rusty-cpc-open-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let tape_zip = root.join("jeu.ZIP");
        std::fs::write(&tape_zip, cpc_formats::zip::create(&[("lisez.txt", b"x"), ("jeu.cdt", b"cdt")])).unwrap();
        let empty_zip = root.join("vide.zip");
        std::fs::write(&empty_zip, cpc_formats::zip::create(&[("lisez.txt", b"x")])).unwrap();
        let mut fss: Vec<Box<dyn FileSystem>> = vec![Box::new(HostFs)];
        let mut vfs = Vfs { fss: &mut fss };

        assert_eq!(media_kind(&mut vfs, "file:/j/Jeu.DSK", Ui::Fr).unwrap(), (Kind::Disk, "file:/j/Jeu.DSK".into()));
        assert_eq!(media_kind(&mut vfs, "file:/j/a.tzx", Ui::Fr).unwrap().0, Kind::Tape);
        assert_eq!(media_kind(&mut vfs, "file:/j/a.sna", Ui::Fr).unwrap().0, Kind::Snapshot);
        assert_eq!(media_kind(&mut vfs, "file:/j/a.cpr", Ui::Fr).unwrap().0, Kind::Cartridge);
        assert!(media_kind(&mut vfs, "file:/j/a.txt", Ui::Fr).is_err());
        assert_eq!(media_kind(&mut vfs, "file:/j/a.txt", Ui::En).unwrap_err(), "a.txt: unknown file type (.dsk, .cdt, .tzx, .sna, .cpr or .zip)");
        let url = file_url(&tape_zip);
        assert_eq!(media_kind(&mut vfs, &url, Ui::Fr).unwrap(), (Kind::Tape, format!("{url}/jeu.cdt")));
        assert!(media_kind(&mut vfs, &file_url(&empty_zip), Ui::Fr).is_err());
        std::fs::remove_dir_all(&root).unwrap();

        // cartouche : le modèle passe en 6128+ s'il n'est pas un Plus
        let mut cfg = Config { model: Model::Cpc464, ..Default::default() };
        assert_eq!(into_config(&mut cfg, Kind::Cartridge, "c.cpr".into()), None);
        assert_eq!((cfg.model, cfg.cartridge.as_deref()), (Model::Cpc6128Plus, Some("c.cpr")));
        cfg.model = Model::Cpc464Plus;
        into_config(&mut cfg, Kind::Cartridge, "d.cpr".into());
        assert_eq!(cfg.model, Model::Cpc464Plus);
        assert_eq!(into_config(&mut cfg, Kind::Snapshot, "s.sna".into()), Some("s.sna".into()));
        into_config(&mut cfg, Kind::Disk, "a.dsk".into());
        assert_eq!(cfg.disk_a.as_deref(), Some("a.dsk"));
        let cmds = commands(&cfg, Kind::Cartridge, "e.cpr".into());
        assert!(matches!(cmds.as_slice(), [Command::Config(c), Command::PowerOn] if c.cartridge.as_deref() == Some("e.cpr")));
    }
}
