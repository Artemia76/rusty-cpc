//! ROMs système : fichiers attendus par modèle et langue, ROMs incluses dans l'exécutable,
//! identification des ROMs connues.
//! Conception : docs/cycle-en-v/04-conception/hyperviseur.md (CD-ROM).
//!
//! Amstrad CPC ROMs : Copyright (C) Amstrad plc ; Locomotive BASIC et AMSDOS : Copyright (C)
//! Locomotive Software Ltd. Incluses avec l'autorisation d'Amstrad, qui en conserve les droits
//! (assets/roms/LISEZMOI.md).

use crate::config::{model_name, Language};
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use cpc_core::machine::Model;
use cpc_formats::zip::crc32;

/// ROM système connue. CD-ROM-001.
#[derive(Debug)]
pub struct Known {
    /// Nom du fichier attendu dans `roms/` ou `cartridges/`.
    pub file: &'static str,
    pub size: usize,
    /// CRC-32 du fichier entier.
    pub crc: u32,
    /// Description courte (menu Machine).
    pub label: &'static str,
    /// Contenu inclus dans l'exécutable.
    pub data: Option<&'static [u8]>,
}

macro_rules! asset {
    ($f:literal) => {
        Some(include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/roms/", $f)) as &[u8])
    };
}

/// ROMs système connues : celles de MAME (amstrad.cpp) et les cartouches système des Plus,
/// reconnues à la bannière de leur firmware. CD-ROM-001.
pub const KNOWN: [Known; 9] = [
    Known { file: "cpc464.rom", size: 0x8000, crc: 0x4085_2F25, label: "464 anglais (v1)", data: asset!("cpc464.rom") },
    Known { file: "cpc664.rom", size: 0x8000, crc: 0x9AB5_A036, label: "664 anglais (v2)", data: asset!("cpc664.rom") },
    Known { file: "cpc6128.rom", size: 0x8000, crc: 0x9E82_7FE1, label: "6128 anglais (v3)", data: asset!("cpc6128.rom") },
    Known { file: "cpc6128f.rom", size: 0x8000, crc: 0x1574_923B, label: "6128 francais (f3)", data: asset!("cpc6128f.rom") },
    Known { file: "cpc6128sp.rom", size: 0x8000, crc: 0x2FA2_E7D6, label: "6128 espagnol (s3)", data: asset!("cpc6128sp.rom") },
    Known { file: "cpc6128s.rom", size: 0x8000, crc: 0x588B_5540, label: "6128 suedois", data: None },
    Known { file: "amsdos.rom", size: 0x4000, crc: 0x1FE2_2ECD, label: "AMSDOS", data: asset!("amsdos.rom") },
    Known {
        file: "AmstradPlus.v4.cpr",
        size: 131_156,
        crc: 0x61A4_48A4,
        label: "Plus anglaise (v4)",
        data: asset!("AmstradPlus.v4.cpr"),
    },
    Known {
        file: "AmstradPlus.f4.cpr",
        size: 131_156,
        crc: 0x9CED_247B,
        label: "Plus francaise (f4)",
        data: asset!("AmstradPlus.f4.cpr"),
    },
];

/// ROM connue de même contenu. CD-ROM-001.
pub fn identify(data: &[u8]) -> Option<&'static Known> {
    let crc = crc32(data);
    KNOWN.iter().find(|k| k.size == data.len() && k.crc == crc)
}

/// Contenu inclus sous ce nom de fichier. CD-ROM-003.
pub fn embedded(file: &str) -> Option<&'static [u8]> {
    KNOWN.iter().find(|k| k.file == file).and_then(|k| k.data)
}

/// Nom de fichier de la ROM OS + BASIC d'un modèle classique dans une langue : suffixes de MAME
/// (`f` français, `s` suédois-finlandais) et `sp` espagnol (machine `cpc6128sp`). CD-ROM-002.
pub fn rom_file(m: Model, l: Language) -> String {
    let suffix = match l {
        Language::Auto | Language::En => "",
        Language::Fr => "f",
        Language::Es => "sp",
        Language::Sv => "s",
    };
    format!("cpc{}{suffix}.rom", model_name(m))
}

/// Nom de fichier de la cartouche système des Plus dans une langue : lettre de la bannière du
/// firmware (`v` anglais, `f` français, `s` espagnol). Pas de Plus suédois : anglais. CD-ROM-002.
pub fn cart_file(l: Language) -> &'static str {
    match l {
        Language::Fr => "AmstradPlus.f4.cpr",
        Language::Es => "AmstradPlus.s4.cpr",
        Language::Auto | Language::En | Language::Sv => "AmstradPlus.v4.cpr",
    }
}

/// Fichiers essayés, dans l'ordre : la langue demandée (déjà résolue), puis l'anglais. CD-ROM-003.
pub fn candidates(m: Model, l: Language) -> Vec<String> {
    let name = |l| if m.profile().plus { String::from(cart_file(l)) } else { rom_file(m, l) };
    let (want, en) = (name(l), name(Language::En));
    if want == en {
        vec![want]
    } else {
        vec![want, en]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Vérifie : CD-ROM-001 (contenu inclus = empreinte de la table)
    #[test]
    fn embedded_roms_match_table() {
        for k in &KNOWN {
            if let Some(d) = k.data {
                assert_eq!((d.len(), crc32(d)), (k.size, k.crc), "{}", k.file);
                assert_eq!(identify(d).map(|x| x.file), Some(k.file));
            }
        }
        assert_eq!(KNOWN.iter().filter(|k| k.data.is_some()).count(), 8);
        assert!(identify(&[0; 0x8000]).is_none());
        let mut bad = embedded("cpc6128.rom").unwrap().to_vec();
        bad[100] ^= 1;
        assert!(identify(&bad).is_none(), "un octet change : non reconnue");
    }

    /// Vérifie : CD-ROM-002, CD-ROM-003
    #[test]
    fn names_by_model_and_language() {
        assert_eq!(rom_file(Model::Cpc6128, Language::Fr), "cpc6128f.rom");
        assert_eq!(rom_file(Model::Cpc6128, Language::Es), "cpc6128sp.rom");
        assert_eq!(rom_file(Model::Cpc6128, Language::Sv), "cpc6128s.rom");
        assert_eq!(rom_file(Model::Cpc464, Language::En), "cpc464.rom");
        assert_eq!(candidates(Model::Cpc464, Language::Fr), ["cpc464f.rom", "cpc464.rom"]);
        assert_eq!(candidates(Model::Cpc664, Language::En), ["cpc664.rom"]);
        assert_eq!(candidates(Model::Cpc6128Plus, Language::Fr), ["AmstradPlus.f4.cpr", "AmstradPlus.v4.cpr"]);
        assert_eq!(candidates(Model::Cpc464Plus, Language::Sv), ["AmstradPlus.v4.cpr"]);
        // chaque modèle a au moins sa ROM anglaise incluse
        for m in crate::config::MODELS {
            assert!(candidates(m, Language::En).iter().all(|f| embedded(f).is_some()), "{m:?}");
        }
    }
}
