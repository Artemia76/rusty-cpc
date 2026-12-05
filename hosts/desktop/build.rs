//! Windows : icône et informations de version dans l'exécutable (CD-DSK-020).

fn main() {
    println!("cargo:rerun-if-changed=../../assets/icons/rusty-cpc.ico");
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/icons/rusty-cpc.ico");
        res.set("FileDescription", "Rusty CPC");
        res.set("ProductName", "Rusty CPC");
        res.set("CompanyName", "Rusty CPC");
        res.set("LegalCopyright", "GPL-3.0-or-later");
        res.compile().expect("ressources Windows");
    }
}
