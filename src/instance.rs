//! Une instance de jeu séparée par serveur (Prism intégré) et ses paramètres.
//! Citizen et The Last Day ont chacun leurs mods, configs, resource packs, sauvegardes,
//! logs et réglages Java : leurs fichiers ne sont jamais mélangés.

use crate::{config, prism, remote::ServerDef, servers, sync, Progress};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Settings {
    pub ram_mb: u32,
    pub jvm_args: String,
    pub width: u32,
    pub height: u32,
    pub fullscreen: bool,
    /// Vide = Java 21 installé automatiquement.
    pub java_path: String,
    pub auto_update: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            ram_mb: config::RAM_DEFAULT_MB,
            jvm_args: "-XX:+UseG1GC".into(),
            width: 1280,
            height: 720,
            fullscreen: false,
            java_path: String::new(),
            auto_update: true,
        }
    }
}

fn settings_path() -> PathBuf {
    config::root_dir().join("reglages.json")
}

pub fn load_all() -> BTreeMap<String, Settings> {
    std::fs::read_to_string(settings_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn save_all(all: &BTreeMap<String, Settings>) {
    let _ = std::fs::create_dir_all(config::root_dir());
    let _ = std::fs::write(settings_path(), serde_json::to_string_pretty(all).unwrap_or_default());
}

pub fn instances_dir() -> PathBuf {
    prism::dir().join("instances")
}

pub fn instance_dir(s: &ServerDef) -> PathBuf {
    let base = prism::installed().map(|e| e.parent().unwrap().join("instances")).unwrap_or_else(instances_dir);
    base.join(&s.instance)
}

/// Dossier de jeu de l'instance (mods, config, resourcepacks, saves, logs…).
pub fn game_dir(s: &ServerDef) -> PathBuf {
    instance_dir(s).join("minecraft")
}

pub fn installed_version(s: &ServerDef) -> Option<String> {
    let st = sync::load_state(&game_dir(s));
    (!st.version.is_empty()).then_some(st.version)
}

pub fn is_pinned(s: &ServerDef) -> bool {
    sync::load_state(&game_dir(s)).pinned
}

/// Écrit (ou met à jour) l'instance Prism : versions du manifeste et réglages du joueur.
pub fn write_instance(s: &ServerDef, m: &sync::Manifest, st: &Settings, java: &Path) -> Result<PathBuf> {
    let inst = instance_dir(s);
    let game = game_dir(s);
    for d in ["mods", "config", "resourcepacks", "saves", "logs"] {
        std::fs::create_dir_all(game.join(d))?;
    }
    let java_path = if st.java_path.trim().is_empty() { java.display().to_string() } else { st.java_path.trim().to_string() };
    let display_name = s.name.split_whitespace().map(|w| {
        let mut c = w.chars();
        c.next().map(|f| f.to_uppercase().collect::<String>() + &c.as_str().to_lowercase()).unwrap_or_default()
    }).collect::<Vec<_>>().join(" ");
    let mut cfg = format!(
        "[General]\nConfigVersion=1.2\nInstanceType=OneSix\nname={display_name}\niconKey=default\n\
         OverrideMemory=true\nMaxMemAlloc={}\nMinMemAlloc={}\n\
         OverrideJavaArgs=true\nJvmArgs={}\n\
         OverrideJavaLocation=true\nJavaPath={}\n\
         OverrideWindow=true\nLaunchMaximized={}\nMinecraftWinWidth={}\nMinecraftWinHeight={}\n",
        st.ram_mb,
        (st.ram_mb / 2).clamp(1024, 4096),
        st.jvm_args.replace('\n', " "),
        java_path.replace('\\', "/"),
        st.fullscreen,
        st.width,
        st.height
    );
    if !s.address.is_empty() {
        cfg.push_str(&format!("JoinServerOnLaunch=true\nJoinServerOnLaunchAddress={}\n", s.address));
    }
    std::fs::write(inst.join("instance.cfg"), cfg)?;
    std::fs::write(
        inst.join("mmc-pack.json"),
        serde_json::to_string_pretty(&json!({
            "components": [
                { "uid": "net.minecraft", "version": m.minecraft, "important": true },
                { "uid": "net.neoforged", "version": m.neoforge }
            ],
            "formatVersion": 1
        }))?,
    )?;
    if !s.address.is_empty() {
        let _ = servers::add_server(&game, &s.name, &s.address);
    }
    Ok(game)
}

/// Installe ou met à jour l'instance d'un serveur. Renvoie le rapport de mise à jour.
pub fn prepare(s: &ServerDef, st: &Settings, update: bool, clean_untracked: bool, progress: &Progress) -> Result<(PathBuf, sync::Report)> {
    progress.step(format!("Préparation de {}…", s.name));
    let exe = prism::ensure(progress)?;
    let java = crate::java::ensure_java(progress, true)?;
    progress.step(format!("Lecture du manifeste de {}…", s.name));
    let m = sync::fetch_manifest(s)?;
    write_instance(s, &m, st, &java)?;
    let game = game_dir(s);
    let report = if update || m.force || sync::load_state(&game).version.is_empty() {
        sync::sync(&game, &m, &sync::Options { clean_untracked, threads: 4 }, progress)?
    } else {
        sync::Report { version: sync::load_state(&game).version, ..Default::default() }
    };
    progress.step("Préparation du lancement…");
    Ok((exe, report))
}

/// Joueur connecté dans Prism (nom, uuid) — lu dans accounts.json, sans toucher aux jetons.
pub fn active_account() -> Option<(String, String)> {
    let home = prism::installed()?.parent()?.to_path_buf();
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(home.join("accounts.json")).ok()?).ok()?;
    let accounts = v["accounts"].as_array()?;
    let pick = accounts.iter().find(|a| a["active"].as_bool() == Some(true)).or_else(|| accounts.first())?;
    let name = pick["profile"]["name"].as_str()?.to_string();
    let id = pick["profile"]["id"].as_str().unwrap_or_default().to_string();
    Some((name, id))
}
