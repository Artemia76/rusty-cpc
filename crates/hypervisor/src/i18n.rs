//! Langue de l'interface de l'hyperviseur : menus, bandeaux, messages.
//! Conception : docs/cycle-en-v/04-conception/hyperviseur.md (CD-I18N).
//!
//! Les textes sont écrits en français dans le code et traduits à l'affichage : `tr` pour un texte
//! fixe, `trf` pour un gabarit dont les `{}` reçoivent les arguments dans l'ordre (l'anglais peut
//! les placer ailleurs). Textes sans accents : la police du menu est celle de la ROM du CPC.

use alloc::format;
use alloc::string::String;
use cpc_formats::FormatError;
use platform_api::FsError;

/// Langue effective de l'interface. CD-I18N-001.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ui {
    Fr,
    En,
    Es,
}

/// Texte `fr` dans la langue `ui`. Une traduction absente est une erreur des tests (en version
/// optimisée, le texte français est rendu). CD-I18N-002.
pub fn tr(ui: Ui, fr: &'static str) -> &'static str {
    tr_in(TEXTS, ui, fr)
}

/// Texte `fr` dans la langue `ui`, cherché dans `table` (textes des hôtes, CD-I18N-005).
pub fn tr_in(table: &'static [(&'static str, &'static str, &'static str)], ui: Ui, fr: &'static str) -> &'static str {
    if ui == Ui::Fr || fr.is_empty() {
        return fr;
    }
    match table.iter().find(|(k, _, _)| *k == fr) {
        Some((_, en, es)) => {
            if ui == Ui::En {
                en
            } else {
                es
            }
        }
        None => {
            debug_assert!(false, "traduction absente : {fr:?}");
            fr
        }
    }
}

/// Gabarit `fr` traduit, ses `{}` remplacés par `args` dans l'ordre. CD-I18N-002.
pub fn trf(ui: Ui, fr: &'static str, args: &[&str]) -> String {
    fill(tr(ui, fr), args)
}

/// `template` dont les `{}` sont remplacés par `args` dans l'ordre.
pub fn fill(template: &str, args: &[&str]) -> String {
    let mut out = String::new();
    let mut args = args.iter();
    let mut rest = template;
    while let Some(i) = rest.find("{}") {
        out.push_str(&rest[..i]);
        out.push_str(args.next().copied().unwrap_or(""));
        rest = &rest[i + 2..];
    }
    out.push_str(rest);
    out
}

/// Cause d'une erreur de fichier ou de format, dans la langue de l'interface. CD-I18N-004.
pub trait Explain {
    fn explain(&self, ui: Ui) -> String;
}

impl Explain for FsError {
    fn explain(&self, ui: Ui) -> String {
        match self {
            FsError::NotFound => tr(ui, "fichier absent").into(),
            FsError::Io(e) => trf(ui, "lecture ou ecriture impossible ({})", &[e]),
            FsError::Unsupported => tr(ui, "operation impossible sur ce support").into(),
            FsError::Network(e) => trf(ui, "erreur reseau ({})", &[e]),
        }
    }
}

impl Explain for FormatError {
    fn explain(&self, ui: Ui) -> String {
        match self {
            FormatError::BadMagic => tr(ui, "format de fichier inconnu").into(),
            FormatError::Truncated => tr(ui, "fichier tronque").into(),
            FormatError::Corrupt(what) => trf(ui, "fichier corrompu ({})", &[what]),
            FormatError::Unsupported(n) => trf(ui, "bloc ou version non pris en charge (&{})", &[&format!("{n:02X}")]),
        }
    }
}

/// Traductions : (français, anglais, espagnol). CD-I18N-002.
pub const TEXTS: &[(&str, &str, &str)] = &[
    ("fichier absent", "file not found", "archivo no encontrado"),
    ("lecture ou ecriture impossible ({})", "cannot read or write ({})", "no se puede leer o escribir ({})"),
    ("operation impossible sur ce support", "not possible on this storage", "no es posible en este soporte"),
    ("erreur reseau ({})", "network error ({})", "error de red ({})"),
    ("format de fichier inconnu", "unknown file format", "formato de archivo desconocido"),
    ("fichier tronque", "truncated file", "archivo truncado"),
    ("fichier corrompu ({})", "corrupt file ({})", "archivo danado ({})"),
    ("bloc ou version non pris en charge (&{})", "unsupported block or version (&{})", "bloque o version no admitidos (&{})"),
    ("auto", "auto", "auto"),
    ("Reprendre", "Resume", "Continuar"),
    ("Medias", "Media", "Medios"),
    ("Machine", "Machine", "Maquina"),
    ("a rallumer", "power on needed", "reiniciar"),
    ("Clavier et manettes", "Keyboard and gamepads", "Teclado y mandos"),
    ("Video", "Video", "Video"),
    ("Systeme", "System", "Sistema"),
    ("Dans les lecteurs", "In the drives", "En las unidades"),
    ("Cassette", "Tape", "Cinta"),
    ("Disquettes", "Disks", "Discos"),
    ("Lecteur A", "Drive A", "Unidad A"),
    ("Lecteur B", "Drive B", "Unidad B"),
    ("Platine", "Tape deck", "Pletina"),
    ("Instantanes", "Snapshots", "Instantaneas"),
    ("vide", "empty", "vacia"),
    ("modifiee", "modified", "modificado"),
    ("Disquette", "Disk", "Disco"),
    ("Dossier", "Folder", "Carpeta"),
    ("Inserer", "Insert", "Insertar"),
    ("Nouvelle disquette...", "New disk...", "Disco nuevo..."),
    ("Retourner (autre face)", "Flip (other side)", "Dar la vuelta (cara)"),
    ("Ejecter", "Eject", "Expulsar"),
    ("Lecteur A deja vide", "Drive A already empty", "Unidad A ya vacia"),
    ("Lecteur B deja vide", "Drive B already empty", "Unidad B ya vacia"),
    ("Protegee en ecriture", "Write protected", "Protegido escritura"),
    ("Pas de cassette", "No tape", "Sin cinta"),
    ("Bande", "Tape", "Cinta"),
    ("Position", "Position", "Posicion"),
    ("Moteur", "Motor", "Motor"),
    ("en marche", "running", "en marcha"),
    ("arrete", "stopped", "parado"),
    ("Touches de la platine", "Deck keys", "Teclas de la pletina"),
    ("Platine (F4 : PLAY)", "Deck (F4: PLAY)", "Pletina (F4: PLAY)"),
    ("Rembobiner", "Rewind", "Rebobinar"),
    ("Nouvelle cassette...", "New tape...", "Cinta nueva..."),
    ("Charger", "Load", "Cargar"),
    ("Sauver", "Save", "Guardar"),
    ("Snapshot rapide", "Quick snapshot", "Instantanea rapida"),
    ("Sauver le rapide", "Quick save", "Guardar rapida"),
    ("Charger le rapide", "Quick load", "Cargar rapida"),
    ("Modele et ROMs", "Model and ROMs", "Modelo y ROMs"),
    ("Modele", "Model", "Modelo"),
    ("Langue", "ROM language", "Idioma ROM"),
    ("Cartouche", "Cartridge", "Cartucho"),
    ("(systeme)", "(system)", "(sistema)"),
    ("ROM systeme", "System ROM", "ROM sistema"),
    ("(du modele)", "(model's)", "(del modelo)"),
    ("Version", "Version", "Version"),
    ("ROMs d'extension", "Expansion ROMs", "ROMs de expansion"),
    ("Peripheriques", "Peripherals", "Perifericos"),
    ("(aucun)", "(none)", "(ninguno)"),
    ("Alimentation", "Power", "Alimentacion"),
    ("Reset", "Reset", "Reset"),
    ("Mise sous tension", "Power on", "Encender"),
    ("(requise)", "(needed)", "(necesario)"),
    ("Agencement", "Layout", "Distribucion"),
    ("Mode (F11)", "Mode (F11)", "Modo (F11)"),
    ("symbolique", "symbolic", "simbolico"),
    ("positionnel", "positional", "posicional"),
    ("Joystick au clavier (F8)", "Keyboard joystick (F8)", "Joystick teclado (F8)"),
    ("Manettes", "Gamepads", "Mandos"),
    ("(aucune)", "(none)", "(ninguno)"),
    ("Echanger les joysticks", "Swap joysticks", "Cambiar joysticks"),
    ("Moniteur", "Monitor", "Monitor"),
    ("vert", "green", "verde"),
    ("couleur", "colour", "color"),
    ("Taille de la fenetre", "Window size", "Tamano de ventana"),
    ("Plein ecran (F2)", "Full screen (F2)", "Pantalla completa (F2)"),
    ("Volume", "Volume", "Volumen"),
    ("Stereo", "Stereo", "Estereo"),
    ("Son de la cassette", "Tape sound", "Sonido de la cinta"),
    ("Langue des menus", "Menu language", "Idioma de menus"),
    ("Sauver la configuration", "Save settings", "Guardar configuracion"),
    ("(sauvee aussi a chaque changement)", "(also saved on every change)", "(tambien en cada cambio)"),
    ("Raccourcis", "Shortcuts", "Atajos"),
    ("Debogage", "Debugging", "Depuracion"),
    ("Serveur GDB", "GDB server", "Servidor GDB"),
    ("Adresse", "Address", "Direccion"),
    ("Client", "Client", "Cliente"),
    ("connecte", "connected", "conectado"),
    ("(eteint a chaque demarrage)", "(off at every start)", "(apagado en cada arranque)"),
    ("Port", "Port", "Puerto"),
    ("Port du serveur GDB", "GDB server port", "Puerto del servidor GDB"),
    ("Port : de 1 a 65535", "Port: 1 to 65535", "Puerto: de 1 a 65535"),
    ("port {} indisponible", "port {} unavailable", "puerto {} no disponible"),
    ("Entree : changer le port", "Enter: change the port", "Intro: cambiar el puerto"),
    ("Taper le numero     Entree : valider", "Type the number     Enter: confirm", "Escribir el numero     Intro: aceptar"),
    ("Eteindre", "Shut down", "Apagar"),
    ("Redemarrer", "Restart", "Reiniciar"),
    ("Quitter", "Quit", "Salir"),
    ("(vide)", "(empty)", "(vacio)"),
    ("Nom", "Name", "Nombre"),
    ("Format", "Format", "Formato"),
    ("Creer et inserer", "Create and insert", "Crear e insertar"),
    ("Annuler", "Cancel", "Cancelar"),
    ("La bande vierge attend REC :", "The blank tape waits for REC:", "La cinta virgen espera REC:"),
    ("Platine > enregistrement", "Deck > recording", "Pletina > grabacion"),
    ("Nouvelle disquette", "New disk", "Disco nuevo"),
    ("Nouvelle cassette", "New tape", "Cinta nueva"),
    ("-> platine", "-> deck", "-> pletina"),
    ("Inserer une cassette", "Insert a tape", "Insertar una cinta"),
    ("Charger un snapshot", "Load a snapshot", "Cargar instantanea"),
    ("ROM du Multiface II", "Multiface II ROM", "ROM del Multiface II"),
    ("(nouvelle disquette ici...)", "(new disk here...)", "(disco nuevo aqui...)"),
    ("(nouvelle cassette ici...)", "(new tape here...)", "(cinta nueva aqui...)"),
    ("(ROM du modele)", "(model's ROM)", "(ROM del modelo)"),
    ("(cartouche systeme)", "(system cartridge)", "(cartucho de sistema)"),
    ("(vider le slot)", "(empty the slot)", "(vaciar el slot)"),
    ("(retirer le Multiface)", "(remove the Multiface)", "(quitar el Multiface)"),
    ("(aucun fichier)", "(no file)", "(ningun fichero)"),
    ("Retour", "Back", "Volver"),
    ("vierge", "blank", "virgen"),
    ("fin de bande", "end of tape", "fin de cinta"),
    ("Nom vide", "Empty name", "Nombre vacio"),
    ("bloc {}/{}", "block {}/{}", "bloque {}/{}"),
    ("Lecteur {}", "Drive {}", "Unidad {}"),
    ("{} ajoutee(s)", "{} added", "{} anadida(s)"),
    ("Creer et inserer en {}", "Create and insert in {}", "Crear e insertar en {}"),
    ("-> lecteur {}", "-> drive {}", "-> unidad {}"),
    ("Inserer en {}", "Insert in {}", "Insertar en {}"),
    ("ROM du slot {}", "Slot {} ROM", "ROM del slot {}"),
    ("{} existe deja", "{} already exists", "{} ya existe"),
    ("Pas de disquette en {}", "No disk in {}", "Sin disco en {}"),
    ("Entree : revenir", "Enter: go back", "Intro: volver"),
    ("Entree : reprendre l'emulation", "Enter: resume emulation", "Intro: continuar la emulacion"),
    ("Entree : creer une disquette vierge", "Enter: create a blank disk", "Intro: crear un disco virgen"),
    ("Entree : inserer l'autre face", "Enter: insert the other side", "Intro: insertar la otra cara"),
    ("Entree : ejecter (sauvee si modifiee)", "Enter: eject (saved if modified)", "Intro: expulsar (guardado si cambia)"),
    ("<- -> : arret / lecture / enregistrement", "<- ->: stop / play / record", "<- ->: parar / leer / grabar"),
    ("Entree : retour au debut de la bande", "Enter: back to start of tape", "Intro: volver al inicio de la cinta"),
    ("Entree : creer une cassette vierge", "Enter: create a blank tape", "Intro: crear una cinta virgen"),
    ("Entree : ejecter (sauvee si enregistree)", "Enter: eject (saved if recorded)", "Intro: expulsar (guardada si grabada)"),
    ("Entree : sauver sous le nom affiche", "Enter: save under the name shown", "Intro: guardar con el nombre indicado"),
    ("Entree : rallumer (modele et ROMs)", "Enter: power on (model and ROMs)", "Intro: encender (modelo y ROMs)"),
    ("Entree : eteindre l'appareil", "Enter: shut the device down", "Intro: apagar el aparato"),
    ("Entree : redemarrer l'appareil", "Enter: restart the device", "Intro: reiniciar el aparato"),
    ("Entree : quitter Rusty CPC", "Enter: quit Rusty CPC", "Intro: salir de Rusty CPC"),
    ("Entree : creer le fichier", "Enter: create the file", "Intro: crear el fichero"),
    ("Entree : annuler", "Enter: cancel", "Intro: cancelar"),
    ("Entree : creer dans ce dossier", "Enter: create in this folder", "Intro: crear en esta carpeta"),
    ("Entree : dossier parent", "Enter: parent folder", "Intro: carpeta superior"),
    ("Entree : ouvrir le dossier", "Enter: open the folder", "Intro: abrir la carpeta"),
    ("Entree : charger", "Enter: load", "Intro: cargar"),
    ("Entree : inserer     Echap : annuler", "Enter: insert     Esc: cancel", "Intro: insertar     Esc: cancelar"),
    ("Entree : valider     F12 : reprendre", "Enter: confirm     F12: resume", "Intro: aceptar     F12: continuar"),
    ("Echap : retour", "Esc: back", "Esc: volver"),
    ("Taper le nom     Retour arriere : effacer", "Type the name     Backspace: erase", "Escribir el nombre     Retroceso: borrar"),
    ("Entree : ouvrir     Echap : retour", "Enter: open     Esc: back", "Intro: abrir     Esc: volver"),
    ("<- -> : changer     Echap : retour", "<- ->: change     Esc: back", "<- ->: cambiar     Esc: volver"),
    ("Entree : parcourir     Echap : retour", "Enter: browse     Esc: back", "Intro: explorar     Esc: volver"),
    ("oui", "on", "si"),
    ("non", "off", "no"),
    ("enregistrement", "recording", "grabacion"),
    ("lecture", "play", "lectura"),
    ("arret", "stop", "parada"),
    ("cassette", "tape", "cinta"),
    ("disque", "disk", "disco"),
    ("Multiface II : 464, 664 et 6128 seulement", "Multiface II: 464, 664 and 6128 only", "Multiface II: solo 464, 664 y 6128"),
    ("plus de numero de snapshot libre", "no free snapshot number left", "no queda numero de instantanea"),
    ("Multiface II branche  (Maj+F12 : STOP)", "Multiface II ready  (Shift+F12: STOP)", "Multiface II listo  (Mayus+F12: STOP)"),
    ("Multiface en cours d'usage : retire a la mise sous tension", "Multiface in use: removed at next power on", "Multiface en uso: se quita al encender"),
    ("Platine vide", "Tape deck empty", "Pletina vacia"),
    ("Snapshot rapide sauve  (F6)", "Quick snapshot saved  (F6)", "Instantanea rapida guardada  (F6)"),
    ("Pas de snapshot rapide (F6)", "No quick snapshot (F6)", "Sin instantanea rapida (F6)"),
    ("Snapshot rapide charge  (F7)", "Quick snapshot loaded  (F7)", "Instantanea rapida cargada  (F7)"),
    ("configuration sauvee", "settings saved", "configuracion guardada"),
    ("Ouvrir le dossier", "Open the folder", "Abrir la carpeta"),
    ("Dossier des medias", "Media folder", "Carpeta de medios"),
    ("Dossier personnel", "Home folder", "Carpeta personal"),
    ("Telechargements", "Downloads", "Descargas"),
    ("dossier des medias ouvert", "media folder opened", "carpeta de medios abierta"),
    ("impossible d'ouvrir le dossier", "cannot open the folder", "no se puede abrir la carpeta"),
    ("plus de numero de capture libre", "no free screenshot number left", "no queda numero de captura"),
    ("Pas de Multiface (menu Machine)", "No Multiface (Machine menu)", "Sin Multiface (menu Maquina)"),
    ("Multiface deja actif", "Multiface already active", "Multiface ya activo"),
    ("STOP du Multiface  (Maj+F12)", "Multiface STOP  (Shift+F12)", "STOP del Multiface  (Mayus+F12)"),
    ("Pas de cassette  (F4)", "No tape  (F4)", "Sin cinta  (F4)"),
    ("Reset  (Maj+F5)", "Reset  (Shift+F5)", "Reset  (Mayus+F5)"),
    ("Reset : Maj+F5", "Reset: Shift+F5", "Reset: Mayus+F5"),
    ("{} (inconnue)", "{} (unknown)", "{} (desconocida)"),
    ("Pas de ROM {} : ROM anglaise", "No {} ROM: English ROM", "Sin ROM en {}: ROM inglesa"),
    ("{} non reconnue (CRC {})", "{} not recognised (CRC {})", "{} no reconocida (CRC {})"),
    ("{} : pas une ROM de Multiface II", "{}: not a Multiface II ROM", "{}: no es una ROM de Multiface II"),
    ("Pas d'autre face pour {}", "No other side for {}", "Sin otra cara para {}"),
    ("Disque {} : {}", "Disk {}: {}", "Disco {}: {}"),
    ("snapshot : {}", "snapshot: {}", "instantanea: {}"),
    ("{} sauvee, lecteur {} vide", "{} saved, drive {} empty", "{} guardado, unidad {} vacia"),
    ("Lecteur {} vide", "Drive {} empty", "Unidad {} vacia"),
    ("Disque {} protege en ecriture", "Disk {} write protected", "Disco {} protegido contra escritura"),
    ("Disque {} : ecriture permise", "Disk {}: writing allowed", "Disco {}: escritura permitida"),
    ("Cassette vierge : {}", "Blank tape: {}", "Cinta virgen: {}"),
    ("{} sauvee, platine vide", "{} saved, tape deck empty", "{} guardada, pletina vacia"),
    ("Clavier : {}  (F11)", "Keyboard: {}  (F11)", "Teclado: {}  (F11)"),
    ("Capture : {}", "Screenshot: {}", "Captura: {}"),
    ("Plein ecran : {}  (F2)", "Full screen: {}  (F2)", "Pantalla completa: {}  (F2)"),
    ("Touche PLAY : {}  (F4)", "PLAY key: {}  (F4)", "Tecla PLAY: {}  (F4)"),
    ("enfoncee", "down", "pulsada"),
    ("relevee", "up", "levantada"),
    ("Joystick au clavier : {}  (F8)", "Keyboard joystick: {}  (F8)", "Joystick teclado: {}  (F8)"),
    (">> Acceleration x{}  (F9)", ">> Fast forward x{}  (F9)", ">> Aceleracion x{}  (F9)"),
    ("464 anglais (v1)", "464 English (v1)", "464 ingles (v1)"),
    ("664 anglais (v2)", "664 English (v2)", "664 ingles (v2)"),
    ("6128 anglais (v3)", "6128 English (v3)", "6128 ingles (v3)"),
    ("6128 francais (f3)", "6128 French (f3)", "6128 frances (f3)"),
    ("6128 espagnol (s3)", "6128 Spanish (s3)", "6128 espanol (s3)"),
    ("6128 suedois", "6128 Swedish", "6128 sueco"),
    ("AMSDOS", "AMSDOS", "AMSDOS"),
    ("Plus anglaise (v4)", "Plus English (v4)", "Plus ingles (v4)"),
    ("Plus francaise (f4)", "Plus French (f4)", "Plus frances (f4)"),
    ("F1      Aide (cette page)", "F1      Help (this page)", "F1      Ayuda (esta pagina)"),
    ("F2      Plein ecran", "F2      Full screen", "F2      Pantalla completa"),
    ("F3      Capture d'ecran", "F3      Screenshot", "F3      Captura de pantalla"),
    ("F4      Touche PLAY de la cassette", "F4      Tape PLAY key", "F4      Tecla PLAY de la cinta"),
    ("Maj+F5  Reset", "Shift+F5 Reset", "Mayus+F5 Reset"),
    ("F6      Sauver le snapshot rapide", "F6      Quick save snapshot", "F6      Guardar instantanea rapida"),
    ("F7      Charger le snapshot rapide", "F7      Quick load snapshot", "F7      Cargar instantanea rapida"),
    ("F8      Joystick au clavier", "F8      Keyboard joystick", "F8      Joystick en el teclado"),
    ("F9      Accelerer (maintenir)", "F9      Fast forward (hold)", "F9      Acelerar (mantener)"),
    ("F10     Medias", "F10     Media", "F10     Medios"),
    ("Maj+F10 Retourner la disquette A", "Shift+F10 Flip disk A", "Mayus+F10 Dar la vuelta al disco A"),
    ("F11     Clavier symbolique/positionnel", "F11     Symbolic/positional keyboard", "F11     Teclado simbolico/posicional"),
    ("F12     Menu / reprendre", "F12     Menu / resume", "F12     Menu / continuar"),
    ("Maj+F12 STOP du Multiface II", "Shift+F12 Multiface II STOP", "Mayus+F12 STOP del Multiface II"),
    ("ROMs du CPC : (C) Amstrad plc,", "CPC ROMs: (C) Amstrad plc,", "ROMs del CPC: (C) Amstrad plc,"),
    ("BASIC et AMSDOS : (C) Locomotive", "BASIC and AMSDOS: (C) Locomotive", "BASIC y AMSDOS: (C) Locomotive"),
    ("Software. Incluses avec l'autorisation", "Software. Included with the permission", "Software. Incluidas con el permiso"),
    ("d'Amstrad, qui en garde les droits.", "of Amstrad, which keeps its copyright.", "de Amstrad, que conserva sus derechos."),
    ("anglais", "English", "ingles"),
    ("francais", "French", "frances"),
    ("espagnol", "Spanish", "espanol"),
    ("suedois", "Swedish", "sueco"),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Vérifie : CD-I18N-002
    #[test]
    fn table_is_consistent() {
        for (i, (fr, en, es)) in TEXTS.iter().enumerate() {
            assert!(!TEXTS[..i].iter().any(|(k, _, _)| k == fr), "clé en double : {fr:?}");
            for t in [en, es] {
                assert_eq!(fr.matches("{}").count(), t.matches("{}").count(), "{fr:?} -> {t:?}");
                assert!(t.is_ascii(), "police du CPC : {t:?}");
            }
        }
    }

    /// Vérifie : CD-I18N-002
    #[test]
    fn templates() {
        assert_eq!(trf(Ui::Fr, "Lecteur {}", &["A"]), "Lecteur A");
        assert_eq!(trf(Ui::En, "Lecteur {}", &["A"]), "Drive A");
        assert_eq!(tr(Ui::En, "Retour"), "Back");
        assert_eq!(tr(Ui::Es, "Retour"), "Volver");
    }

    /// Vérifie : CD-I18N-004
    #[test]
    fn errors_explained() {
        assert_eq!(FsError::NotFound.explain(Ui::Fr), "fichier absent");
        assert_eq!(FsError::NotFound.explain(Ui::En), "file not found");
        assert_eq!(FormatError::Unsupported(0x15).explain(Ui::Es), "bloque o version no admitidos (&15)");
        for ui in [Ui::Fr, Ui::En, Ui::Es] {
            let all = [
                FsError::Io("x".into()).explain(ui),
                FsError::Unsupported.explain(ui),
                FsError::Network("x".into()).explain(ui),
                FormatError::BadMagic.explain(ui),
                FormatError::Truncated.explain(ui),
                FormatError::Corrupt("x").explain(ui),
            ];
            assert!(all.iter().all(|t| t.is_ascii() && !t.is_empty()));
        }
    }
}
