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

/// Met Citizen Updater dans `mods_dir`, retire les anciennes copies. Renvoie le chemin du .jar.
pub fn install_updater(mods_dir: &Path, progress: &Progress) -> Result<PathBuf> {
    progress.step("Installation de Citizen Updater…");
    std::fs::create_dir_all(mods_dir)?;
    let existing: Vec<PathBuf> = std::fs::read_dir(mods_dir)?
        .flatten()
        .filter(|e| is_updater(&e.file_name().to_string_lossy()))
        .map(|e| e.path())
        .collect();
    let asset = match latest_asset(config::UPDATER_REPO, ".jar") {
        Ok(a) => a,
        Err(e) if !existing.is_empty() => {
            progress.log(format!("GitHub injoignable, on garde Citizen Updater déjà installé ({e})"));
            return Ok(existing[0].clone());
        }
        Err(e) => return Err(e),
    };
    let dest = mods_dir.join(&asset.name);
    if !dest.is_file() {
        net::download(&net::client(), &asset.url, &dest, None)?;
    }
    for old in existing {
        if old != dest {
            let _ = std::fs::remove_file(old);
        }
    }
    progress.log(format!("Citizen Updater : {}", asset.name));
    Ok(dest)
}
