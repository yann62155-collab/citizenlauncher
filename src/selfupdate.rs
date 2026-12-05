//! Mise à jour du launcher lui-même, publiée depuis le panneau web (onglet « Launcher »).
//! Le nouvel exe est téléchargé à côté de l'actuel, vérifié (SHA-256), puis échangé et relancé.

use crate::{net, remote, sync, Progress};
use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::path::PathBuf;

pub const DEFAULT_URL: &str = "http://mc312.boxtoplay.com:30110/launcher/latest.json";

#[derive(Clone, Debug, Deserialize)]
pub struct Update {
    pub version: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub mandatory: bool,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub sha256: String,
    #[serde(default)]
    pub url: String,
}

pub fn current_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Une version plus récente est-elle publiée ?
pub fn check(url: &str) -> Result<Option<Update>> {
    let text = remote::fetch_text(if url.is_empty() { DEFAULT_URL } else { url })?;
    let u: Update = serde_json::from_str(&text).context("réponse du panneau illisible")?;
    if u.version.is_empty() || u.url.is_empty() || u.sha256.is_empty() {
        return Ok(None);
    }
    Ok((remote::compare_versions(current_version(), &u.version) < 0).then_some(u))
}

fn exe_paths() -> Result<(PathBuf, PathBuf, PathBuf)> {
    let exe = std::env::current_exe().context("emplacement du launcher introuvable")?;
    let dir = exe.parent().context("dossier du launcher introuvable")?.to_path_buf();
    let stem = exe.file_stem().and_then(|s| s.to_str()).unwrap_or("CitizenLauncher").to_string();
    let ext = if cfg!(windows) { ".exe" } else { "" };
    Ok((exe, dir.join(format!("{stem}.nouveau{ext}")), dir.join(format!("{stem}.ancien{ext}"))))
}

/// Supprime l'ancienne version laissée par une mise à jour précédente.
pub fn cleanup() {
    if let Ok((_, new, old)) = exe_paths() {
        let _ = std::fs::remove_file(old);
        let _ = std::fs::remove_file(new);
    }
}

/// Télécharge, vérifie, remplace l'exe et relance le launcher. Ne revient pas si tout va bien.
pub fn apply(u: &Update, progress: &Progress) -> Result<()> {
    let (exe, new, old) = exe_paths()?;
    progress.step(format!("Téléchargement du launcher {}…", u.version));
    progress.set_total(1);
    sync::download_resumable(&net::client(), &u.url, &new, &u.sha256).context("téléchargement de la mise à jour")?;
    progress.inc(1);
    progress.step("Installation de la mise à jour…");
    // Sous Windows, un exe en cours d'exécution peut être renommé mais pas écrasé.
    let _ = std::fs::remove_file(&old);
    std::fs::rename(&exe, &old).context("impossible de remplacer le launcher (droits d'écriture ?)")?;
    if let Err(e) = std::fs::rename(&new, &exe) {
        let _ = std::fs::rename(&old, &exe); // on remet l'ancien
        bail!("installation de la mise à jour impossible : {e}");
    }
    std::process::Command::new(&exe).arg("--apres-maj").spawn().context("redémarrage du launcher")?;
    std::process::exit(0);
}
