fn main() {
    // Citizen Updater intégré dans l'exe (mis dans assets/updater/ par GitHub Actions avant la compilation).
    println!("cargo::rustc-check-cfg=cfg(embedded_updater)");
    println!("cargo:rerun-if-changed=assets/updater");
    if let Ok(dir) = std::fs::read_dir("assets/updater") {
        for e in dir.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.to_lowercase().ends_with(".jar") {
                println!("cargo:rustc-cfg=embedded_updater");
                println!("cargo:rustc-env=CITIZEN_UPDATER_NAME={name}");
                println!("cargo:rustc-env=CITIZEN_UPDATER_PATH={}", e.path().canonicalize().unwrap().display());
                break;
            }
        }
    }
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "Citizen");
        res.set("FileDescription", "Installateur Citizen");
        let _ = res.compile();
    }
}
