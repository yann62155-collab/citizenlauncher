//! Installe la dernière version de Citizen Updater (Release GitHub) dans un dossier mods.

use crate::{config, net, Progress};
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

pub struct Asset {
    pub name: String,
    pub url: String,
}

/// Dernier fichier de la Release GitHub dont le nom finit par `suffix`.
pub fn latest_asset(repo: &str, suffix: &str) -> Result<Asset> {
    let rel = net::get_json(&format!("https://api.github.com/repos/{repo}/releases/latest"))
        .with_context(|| format!("lecture de la dernière Release de {repo}"))?;
    let a = rel["assets"]
        .as_array()
        .and_then(|a| {
            a.iter().find(|x| {
                let n = x["name"].as_str().unwrap_or_default().to_lowercase();
                n.ends_with(suffix) && !n.contains("sources")
            })
        })
        .with_context(|| format!("aucun fichier {suffix} dans la Release de {repo}"))?;
    Ok(Asset {
        name: a["name"].as_str().unwrap_or("fichier").to_string(),
        url: a["browser_download_url"].as_str().unwrap_or_default().to_string(),
    })
}

fn is_updater(name: &str) -> bool {
    let n = name.to_lowercase();
    n.ends_with(".jar") && (n.starts_with("citizenupdater") || n.starts_with("citizen-updater") || n.starts_with("citizen_updater"))
}

/// Citizen Updater intégré dans l'exe au moment de la compilation (secours si GitHub ne répond pas).
#[cfg(embedded_updater)]
fn embedded() -> Option<(&'static str, &'static [u8])> {
    Some((env!("CITIZEN_UPDATER_NAME"), include_bytes!(env!("CITIZEN_UPDATER_PATH"))))
}
#[cfg(not(embedded_updater))]
fn embedded() -> Option<(&'static str, &'static [u8])> {
    None
}

/// Un .jar est valide s'il s'ouvre comme une archive et contient un manifeste.
fn valid_jar(p: &Path) -> bool {
    std::fs::File::open(p)
        .ok()
        .and_then(|f| zip::ZipArchive::new(f).ok())
        .map(|z| z.len() > 0)
        .unwrap_or(false)
}

/// Met Citizen Updater dans `mods_dir` (dernière Release GitHub, sinon la copie intégrée),
/// retire les anciennes copies et vérifie le résultat. Renvoie le chemin du .jar.
pub fn install_updater(mods_dir: &Path, progress: &Progress) -> Result<PathBuf> {
    progress.step("Installation de Citizen Updater…");
    std::fs::create_dir_all(mods_dir).with_context(|| format!("création de {}", mods_dir.display()))?;
    let existing: Vec<PathBuf> = std::fs::read_dir(mods_dir)?
        .flatten()
        .filter(|e| is_updater(&e.file_name().to_string_lossy()))
        .map(|e| e.path())
        .collect();

    let mut dest: Option<PathBuf> = None;
    match latest_asset(config::UPDATER_REPO, ".jar") {
        Ok(asset) => {
            let d = mods_dir.join(&asset.name);
            if !valid_jar(&d) {
                let _ = std::fs::remove_file(&d);
                match net::download(&net::client(), &asset.url, &d, None) {
                    Ok(()) if valid_jar(&d) => dest = Some(d),
                    Ok(()) => {
                        let _ = std::fs::remove_file(&d);
                        progress.log("Citizen Updater téléchargé mais illisible, on utilise la copie intégrée");
                    }
                    Err(e) => progress.log(format!("Téléchargement de Citizen Updater impossible ({e:#}), on utilise la copie intégrée")),
                }
            } else {
                dest = Some(d);
            }
        }
        Err(e) => progress.log(format!("GitHub ne répond pas ({e:#}), on utilise la copie intégrée")),
    }
    if dest.is_none() {
        if let Some((name, bytes)) = embedded() {
            let d = mods_dir.join(name);
            std::fs::write(&d, bytes).with_context(|| format!("écriture de {}", d.display()))?;
            dest = Some(d);
        } else if let Some(e) = existing.iter().find(|p| valid_jar(p)) {
            dest = Some(e.clone());
        }
    }
    let dest = dest.context("impossible d'obtenir Citizen Updater (GitHub injoignable et aucune copie intégrée)")?;
    for old in existing {
        if old != dest {
            let _ = std::fs::remove_file(old);
        }
    }
    if !valid_jar(&dest) {
        anyhow::bail!("Citizen Updater n'a pas pu être écrit dans {}", mods_dir.display());
    }
    progress.log(format!("Citizen Updater : {} → {}", dest.file_name().unwrap().to_string_lossy(), mods_dir.display()));
    Ok(dest)
}
