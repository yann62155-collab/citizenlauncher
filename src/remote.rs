//! Configuration distante (serveurs, adresses, actualités) et manifestes des serveurs.
//! Publiés dans le dossier `serveurs/` du dépôt GitHub : l'admin les modifie, les joueurs
//! reçoivent les changements au prochain démarrage du launcher.

use crate::{config, net};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

pub const CONFIG_URL: &str = "https://raw.githubusercontent.com/yann62155-collab/citizenlauncher/main/serveurs/launcher.json";
const EMBEDDED: &str = include_str!("../serveurs/launcher.json");

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Source {
    /// "updater" : mods servis par Citizen Updater installé sur le serveur Minecraft.
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub host: String,
    #[serde(default)]
    pub port: u16,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ServerDef {
    pub id: String,
    pub instance: String,
    pub name: String,
    #[serde(default)]
    pub ribbon: String,
    #[serde(default)]
    pub tagline: String,
    #[serde(default)]
    pub theme: String,
    #[serde(default)]
    pub address: String,
    #[serde(default)]
    pub features: Vec<String>,
    #[serde(default)]
    pub source: Option<Source>,
    #[serde(default)]
    pub manifest: String,
    #[serde(default)]
    pub force_update: bool,
    /// « ouvert » (défaut), « developpement » ou « maintenance ».
    #[serde(default)]
    pub etat: String,
    /// Version NeoForge imposée par le launcher (prioritaire sur le manifeste du panneau).
    #[serde(default)]
    pub neoforge: String,
}

impl ServerDef {
    /// Le serveur est-il fermé aux joueurs (en développement ou en maintenance) ?
    pub fn closed(&self) -> Option<&'static str> {
        match self.etat.as_str() {
            "developpement" => Some("EN DÉVELOPPEMENT"),
            "maintenance" => Some("EN MAINTENANCE"),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct News {
    #[serde(default)]
    pub server: String,
    pub title: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub date: String,
    /// info, evenement, maintenance, maj
    #[serde(default, rename = "type")]
    pub kind: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct RemoteConfig {
    #[serde(default)]
    pub launcher_version_min: String,
    #[serde(default)]
    pub annonce: String,
    /// Adresse du fichier de mise à jour du launcher (panneau web). Vide = adresse par défaut.
    #[serde(default)]
    pub launcher_update_url: String,
    /// Adresse des actualités publiées depuis le panneau web. Vide = adresse par défaut.
    #[serde(default)]
    pub news_url: String,
    #[serde(default)]
    pub annonce_type: String,
    pub servers: Vec<ServerDef>,
    #[serde(default)]
    pub news: Vec<News>,
}

impl RemoteConfig {
    pub fn server(&self, id: &str) -> Option<&ServerDef> {
        self.servers.iter().find(|s| s.id == id)
    }
}

fn cache_path() -> std::path::PathBuf {
    config::root_dir().join("cache").join("launcher.json")
}

/// Configuration : en ligne, sinon la dernière reçue, sinon celle intégrée au launcher.
/// Le booléen indique si elle vient d'être reçue en ligne.
pub fn load() -> (RemoteConfig, bool) {
    if let Ok(text) = fetch_text(CONFIG_URL) {
        if let Ok(c) = serde_json::from_str::<RemoteConfig>(&text) {
            let _ = std::fs::create_dir_all(cache_path().parent().unwrap());
            let _ = std::fs::write(cache_path(), &text);
            return (c, true);
        }
    }
    if let Ok(text) = std::fs::read_to_string(cache_path()) {
        if let Ok(c) = serde_json::from_str(&text) {
            return (c, false);
        }
    }
    (serde_json::from_str(EMBEDDED).expect("configuration intégrée valide"), false)
}

pub const DEFAULT_NEWS_URL: &str = "http://mc312.boxtoplay.com:30110/launcher/news.json";

#[derive(Clone, Debug, Default, Deserialize)]
pub struct PanelNews {
    #[serde(default)]
    pub annonce: String,
    #[serde(default)]
    pub annonce_type: String,
    #[serde(default)]
    pub news: Vec<News>,
}

/// Actualités et bandeau publiés depuis le panneau web (onglet Actualités).
pub fn fetch_panel_news(cfg: &RemoteConfig) -> Result<PanelNews> {
    let url = if cfg.news_url.is_empty() { DEFAULT_NEWS_URL } else { &cfg.news_url };
    Ok(serde_json::from_str(&fetch_text(url)?)?)
}

pub fn fetch_text(url: &str) -> Result<String> {
    let r = net::client().get(url).timeout(std::time::Duration::from_secs(15)).send().with_context(|| format!("connexion à {url}"))?;
    if !r.status().is_success() {
        bail!("{url} a répondu {}", r.status());
    }
    Ok(r.text()?)
}

/// La version du launcher est-elle trop ancienne pour la configuration distante ?
pub fn launcher_outdated(cfg: &RemoteConfig) -> bool {
    !cfg.launcher_version_min.is_empty() && compare_versions(env!("CARGO_PKG_VERSION"), &cfg.launcher_version_min) < 0
}

pub fn compare_versions(a: &str, b: &str) -> i32 {
    let p = |s: &str| s.split(['.', '-']).map(|x| x.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
    let (a, b) = (p(a), p(b));
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (a.get(i).copied().unwrap_or(0), b.get(i).copied().unwrap_or(0));
        if x != y {
            return if x < y { -1 } else { 1 };
        }
    }
    0
}

#[cfg(test)]
mod tests {
    #[test]
    fn integree_valide() {
        let c: super::RemoteConfig = serde_json::from_str(super::EMBEDDED).unwrap();
        assert_eq!(c.servers.len(), 2);
        assert!(c.server("thelastday").is_some());
        assert_eq!(super::compare_versions("3.0.0", "3.0.1"), -1);
        assert_eq!(super::compare_versions("3.1", "3.0.9"), 1);
    }
}
