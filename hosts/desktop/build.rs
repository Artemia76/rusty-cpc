//! Windows : icône et informations de version dans l'exécutable (CD-DSK-020).
//! macOS avec SDL2 lié : runtime de clang (CD-DSK-020).

fn main() {
    println!("cargo:rerun-if-changed=../../assets/icons/rusty-cpc.ico");
    // SDL2 compilé (static-sdl) teste la version du système avec `@available`, qui appelle
    // `__isPlatformVersionAtLeast` de la bibliothèque clang_rt.osx ; rustc ne la lie pas d'office.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") && std::env::var_os("CARGO_FEATURE_STATIC_SDL").is_some() {
        let out = std::process::Command::new("clang").arg("--print-resource-dir").output().expect("clang --print-resource-dir");
        let dir = String::from_utf8_lossy(&out.stdout).trim().to_string();
        println!("cargo:rustc-link-search=native={dir}/lib/darwin");
        println!("cargo:rustc-link-lib=static=clang_rt.osx");
    }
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
