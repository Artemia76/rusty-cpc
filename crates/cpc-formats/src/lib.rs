//! Formats de médias CPC : disquettes DSK/EDSK, cassettes TZX/CDT, snapshots SNA, archives ZIP.
//! Indépendant de `cpc-core` (AR-FMT).
#![no_std]
extern crate alloc;

pub mod cpr;
pub mod dsk;
pub mod rom;
pub mod sna;
pub mod tzx;
pub mod zip;

/// Erreurs de lecture d'un média.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormatError {
    /// Signature de fichier inconnue.
    BadMagic,
    /// Fichier plus court que ce qu'annonce son contenu.
    Truncated,
    /// Contenu incohérent.
    Corrupt(&'static str),
    /// Type de bloc ou version non pris en charge.
    Unsupported(u8),
}
