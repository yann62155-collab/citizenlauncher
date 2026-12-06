//! Installation de Java 21 (Eclipse Temurin, via l'API Adoptium) dans %APPDATA%\.citizen\java.

use crate::{config, net, Progress};
use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};

fn os_arch() -> (&'static str, &'static str) {
    let os = if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "mac"
    } else {
        "linux"
    };
    let arch = if cfg!(target_arch = "aarch64") { "aarch64" } else { "x64" };
    (os, arch)
}

fn java_home() -> PathBuf {
    config::root_dir().join("java").join(format!("jre-{}", config::JAVA_MAJOR))
}

fn find_bin(home: &Path, gui: bool) -> Option<PathBuf> {
    let name = if cfg!(windows) {
        if gui { "javaw.exe" } else { "java.exe" }
    } else {
        "java"
    };
    let direct = home.join("bin").join(name);
    if direct.is_file() {
        return Some(direct);
    }
    // L'archive contient un sous-dossier (jdk-21.x.y+z-jre).
    for e in std::fs::read_dir(home).ok()?.flatten() {
        let p = e.path();
        for cand in [p.join("bin").join(name), p.join("Contents/Home/bin").join(name)] {
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}

static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Renvoie le chemin de java (javaw sous Windows si `gui`), en l'installant si besoin.
pub fn ensure_java(progress: &Progress, gui: bool) -> Result<PathBuf> {
    // Une seule installation à la fois (plusieurs tâches peuvent demander Java en même temps).
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let home = java_home();
    if let Some(b) = find_bin(&home, gui) {
        return Ok(b);
    }
    progress.step(format!("Téléchargement de Java {}…", config::JAVA_MAJOR));
    let (os, arch) = os_arch();
    let url = format!(
        "https://api.adoptium.net/v3/binary/latest/{}/ga/{os}/{arch}/jre/hotspot/normal/eclipse",
        config::JAVA_MAJOR
    );
    let archive = config::root_dir().join("java").join(if os == "windows" { "jre.zip" } else { "jre.tar.gz" });
    let _ = std::fs::remove_file(&archive);
    net::download(&net::client(), &url, &archive, None).context("téléchargement de Java")?;
    progress.step("Installation de Java…");
    // Extraction dans un dossier temporaire, puis renommage : jamais de Java à moitié installé.
    let tmp = home.with_extension("installation");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp)?;
    if os == "windows" {
        let f = std::fs::File::open(&archive)?;
        zip::ZipArchive::new(f)?.extract(&tmp)?;
    } else {
        let status = std::process::Command::new("tar")
            .arg("xzf")
            .arg(&archive)
            .arg("-C")
            .arg(&tmp)
            .status()?;
        if !status.success() {
            bail!("extraction de Java impossible");
        }
    }
    let _ = std::fs::remove_file(&archive);
    let _ = std::fs::remove_dir_all(&home);
    std::fs::rename(&tmp, &home).context("installation de Java")?;
    find_bin(&home, gui).context("Java est installé mais introuvable")
}
