//! Couche HYPERVISEUR : menus, configuration, correspondance clavier, sources de fichiers.
//! Conception : docs/cycle-en-v/04-conception/hyperviseur.md.
#![no_std]
extern crate alloc;

pub mod config;
pub mod gdb;
pub mod i18n;
pub mod keyboard;
pub mod keymap;
pub mod menu;
pub mod png;
pub mod roms;
pub mod session;
pub mod ui;
pub mod vfs;
