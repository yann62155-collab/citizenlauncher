//! Installation de NeoForge 21.1.215 (installateur officiel) et outils autour des fichiers de version.

use crate::{config, net, Progress};
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;

const LIBS_URL: &str = "https://libraries.minecraft.net/";

fn os_name() -> &'static str {
    if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "osx"
    } else {
        "linux"
    }
}


/// Règles Mojang (OS / fonctionnalités). Les « features » sont toutes considérées désactivées.
pub fn rules_allow(v: &Value) -> bool {
    let Some(rules) = v.get("rules").and_then(|r| r.as_array()) else {
        return true;
    };
    let mut allowed = false;
    for rule in rules {
        let mut matches = true;
        if let Some(os) = rule.get("os") {
            if let Some(n) = os.get("name").and_then(|n| n.as_str()) {
                if n != os_name() {
                    matches = false;
                }
            }
            if let Some(a) = os.get("arch").and_then(|n| n.as_str()) {
                if a == "x86" && cfg!(target_pointer_width = "64") {
                    matches = false;
                }
            }
        }
        if let Some(f) = rule.get("features").and_then(|f| f.as_object()) {
            if !f.is_empty() {
                matches = false;
            }
        }
        if matches {
            allowed = rule.get("action").and_then(|a| a.as_str()) == Some("allow");
        }
    }
    allowed
}

/// "groupe:artefact:version[:classifieur][@ext]" -> chemin relatif dans libraries/.
pub fn maven_path(name: &str) -> Option<String> {
    let (coords, ext) = match name.split_once('@') {
        Some((c, e)) => (c, e),
        None => (name, "jar"),
    };
    let parts: Vec<&str> = coords.split(':').collect();
    if parts.len() < 3 {
        return None;
    }
    let group = parts[0].replace('.', "/");
    let (artifact, version) = (parts[1], parts[2]);
    let file = match parts.get(3) {
        Some(c) => format!("{artifact}-{version}-{c}.{ext}"),
        None => format!("{artifact}-{version}.{ext}"),
    };
    Some(format!("{group}/{artifact}/{version}/{file}"))
}


struct Lib {
    name: String,
    path: PathBuf,
    url: Option<String>,
}

fn libraries(version: &Value, root: &Path) -> Vec<Lib> {
    let libdir = root.join("libraries");
    let mut out = vec![];
    for l in version["libraries"].as_array().into_iter().flatten() {
        if !rules_allow(l) {
            continue;
        }
        let Some(name) = l["name"].as_str() else { continue };
        let art = &l["downloads"]["artifact"];
        let rel = art["path"].as_str().map(String::from).or_else(|| maven_path(name));
        let Some(rel) = rel else { continue };
        let url = match art["url"].as_str() {
            Some(u) if !u.is_empty() => Some(u.to_string()),
            Some(_) => None, // fichier généré localement par l'installateur NeoForge
            None => {
                let base = l["url"].as_str().unwrap_or(LIBS_URL);
                let base = if base.ends_with('/') { base.to_string() } else { format!("{base}/") };
                Some(format!("{base}{rel}"))
            }
        };
        out.push(Lib {
            name: name.to_string(),
            path: libdir.join(&rel),
            url,
        });
    }
    out
}

fn read_json(p: &Path) -> Result<Value> {
    let s = std::fs::read_to_string(p).with_context(|| format!("lecture de {}", p.display()))?;
    Ok(serde_json::from_str(&s)?)
}

fn version_json_path(root: &Path, id: &str) -> PathBuf {
    root.join("versions").join(id).join(format!("{id}.json"))
}

/// Fichier attendu par l'installateur NeoForge dans le dossier cible.
pub fn ensure_launcher_profiles(dir: &Path) -> Result<()> {
    let p = dir.join("launcher_profiles.json");
    if !p.exists() {
        std::fs::create_dir_all(dir)?;
        std::fs::write(&p, serde_json::to_string_pretty(&json!({ "profiles": {}, "version": 3 }))?)?;
    }
    Ok(())
}

/// Lance l'installateur officiel NeoForge en mode client vers `target` (dossier type .minecraft).
pub fn run_neoforge_installer(target: &Path, java: &Path, progress: &Progress) -> Result<()> {
    progress.step(format!("Installation de NeoForge {}…", config::NEOFORGE_VERSION));
    ensure_launcher_profiles(target)?;
    let v = config::NEOFORGE_VERSION;
    let url = format!("https://maven.neoforged.net/releases/net/neoforged/neoforge/{v}/neoforge-{v}-installer.jar");
    let inst = config::root_dir().join("cache").join(format!("neoforge-{v}-installer.jar"));
    net::download(&net::client(), &url, &inst, None)?;
    let mut cmd = Command::new(java);
    cmd.arg("-jar").arg(&inst).arg("--install-client").arg(target);
    cmd.current_dir(inst.parent().unwrap());
    hide_window(&mut cmd);
    let out = cmd.output().context("lancement de l'installateur NeoForge")?;
    for line in String::from_utf8_lossy(&out.stdout).lines().rev().take(5).collect::<Vec<_>>().into_iter().rev() {
        progress.log(line.to_string());
    }
    if !out.status.success() || !version_json_path(target, config::NEOFORGE_VERSION_ID).is_file() {
        bail!(
            "l'installateur NeoForge a échoué : {}",
            String::from_utf8_lossy(&out.stderr).lines().last().unwrap_or("raison inconnue")
        );
    }
    Ok(())
}

#[cfg(windows)]
pub fn hide_window(cmd: &mut Command) {
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
}
#[cfg(not(windows))]
pub fn hide_window(_cmd: &mut Command) {}

/// Vérifie qu'une installation NeoForge est complète dans `dir` (type .minecraft).
/// Renvoie la liste des fichiers manquants.
pub fn check_neoforge(dir: &Path) -> Result<Vec<String>> {
    let child = read_json(&version_json_path(dir, config::NEOFORGE_VERSION_ID))?;
    Ok(libraries(&child, dir)
        .into_iter()
        .filter(|l| l.url.is_none() && !l.path.is_file())
        .map(|l| l.name)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn maven() {
        assert_eq!(
            maven_path("net.neoforged:neoforge:21.1.215:universal").unwrap(),
            "net/neoforged/neoforge/21.1.215/neoforge-21.1.215-universal.jar"
        );
        assert_eq!(maven_path("a.b:c:1@zip").unwrap(), "a/b/c/1/c-1.zip");
    }
    #[test]
    fn rules() {
        let v = json!({"rules":[{"action":"allow"},{"action":"disallow","os":{"name":"nope"}}]});
        assert!(rules_allow(&v));
        let f = json!({"rules":[{"action":"allow","features":{"is_demo_user":true}}]});
        assert!(!rules_allow(&f));
    }
}
