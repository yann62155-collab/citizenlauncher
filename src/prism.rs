//! Prism Launcher portable intégré au Launcher Citizen (%APPDATA%\.citizen\prism).
//! Prism gère la connexion Microsoft avec sa propre application approuvée par Mojang :
//! le Launcher Citizen n'a donc besoin d'aucune application Azure.

use crate::{config, java, net, Progress};
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

pub fn dir() -> PathBuf {
    config::root_dir().join("prism")
}

fn exe_name() -> &'static str {
    if cfg!(windows) { "prismlauncher.exe" } else { "prismlauncher" }
}

/// Cherche prismlauncher.exe dans le dossier (l'archive peut contenir un sous-dossier).
pub fn find_exe(d: &Path) -> Option<PathBuf> {
    let direct = d.join(exe_name());
    if direct.is_file() {
        return Some(direct);
    }
    for e in std::fs::read_dir(d).ok()?.flatten() {
        let p = e.path().join(exe_name());
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

pub fn installed() -> Option<PathBuf> {
    find_exe(&dir())
}

/// Télécharge Prism portable si besoin et le règle (français, Java 21, pas d'assistant de démarrage).
pub fn ensure(progress: &Progress) -> Result<PathBuf> {
    let d = dir();
    let exe = match find_exe(&d) {
        Some(e) => e,
        None => {
            progress.step("Téléchargement du moteur de jeu (Prism Launcher)…");
            let zip_path = config::root_dir().join("cache").join(format!("prism-{}.zip", config::PRISM_VERSION));
            net::download(&net::client(), &config::prism_url(), &zip_path, None).context("téléchargement de Prism Launcher")?;
            progress.step("Installation du moteur de jeu…");
            std::fs::create_dir_all(&d)?;
            zip::ZipArchive::new(std::fs::File::open(&zip_path)?)?.extract(&d).context("extraction de Prism Launcher")?;
            let _ = std::fs::remove_file(&zip_path);
            find_exe(&d).context("Prism Launcher est téléchargé mais introuvable")?
        }
    };
    let home = exe.parent().unwrap().to_path_buf();
    // Mode portable : Prism garde tout dans son dossier.
    let _ = std::fs::write(home.join("portable.txt"), "");
    configure(&home, progress)?;
    Ok(exe)
}

/// Réglages de Prism écrits une fois (on ne remplace pas ce que le joueur a changé ensuite).
fn configure(home: &Path, progress: &Progress) -> Result<()> {
    let cfg = home.join("prismlauncher.cfg");
    if cfg.is_file() {
        return Ok(());
    }
    let java = java::ensure_java(progress, true)?;
    std::fs::write(
        &cfg,
        format!(
            "[General]\nLanguage=fr\nJavaPath={}\nAutomaticJavaSwitch=true\nAutomaticJavaDownload=true\nIgnoreJavaWizard=true\n\
             MaxMemAlloc={}\nMinMemAlloc=2048\nShowConsole=false\nAutoCloseConsole=true\nCloseAfterLaunch=true\n",
            java.display().to_string().replace('\\', "/"),
            config::RAM_DEFAULT_MB
        ),
    )?;
    Ok(())
}

/// Lance directement une instance (Prism demande la connexion Microsoft la première fois).
pub fn launch(exe: &Path, instance: &str, address: &str) -> Result<()> {
    let mut c = std::process::Command::new(exe);
    c.current_dir(exe.parent().unwrap()).args(["--launch", instance]);
    if !address.is_empty() {
        c.args(["--server", address]);
    }
    c.spawn().context("impossible de démarrer le moteur de jeu")?;
    Ok(())
}

/// Ouvre Prism sans lancer de jeu (gestion des comptes Microsoft).
pub fn open_accounts(exe: &Path) -> Result<()> {
    std::process::Command::new(exe).current_dir(exe.parent().unwrap()).spawn().context("impossible d'ouvrir la gestion des comptes")?;
    Ok(())
}
