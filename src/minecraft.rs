//! Installation de Minecraft 1.21.1 + NeoForge 21.1.215 et lancement du jeu.

use crate::{config, net, Progress};
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

const MANIFEST: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
const ASSETS_URL: &str = "https://resources.download.minecraft.net";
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

fn sep() -> &'static str {
    if cfg!(windows) { ";" } else { ":" }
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

fn lib_key(name: &str) -> String {
    let p: Vec<&str> = name.split('@').next().unwrap_or(name).split(':').collect();
    match p.len() {
        n if n >= 4 => format!("{}:{}:{}", p[0], p[1], p[3]),
        n if n >= 2 => format!("{}:{}", p[0], p[1]),
        _ => name.to_string(),
    }
}

struct Lib {
    name: String,
    path: PathBuf,
    url: Option<String>,
    sha1: Option<String>,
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
            sha1: art["sha1"].as_str().map(String::from),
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

/// Télécharge Minecraft vanilla (json, jar, bibliothèques, ressources).
pub fn install_vanilla(root: &Path, progress: &Progress) -> Result<Value> {
    let id = config::MC_VERSION;
    let vpath = version_json_path(root, id);
    progress.step(format!("Vérification de Minecraft {id}…"));
    let client = net::client();
    if !vpath.is_file() {
        let manifest = net::get_json(MANIFEST)?;
        let entry = manifest["versions"]
            .as_array()
            .and_then(|v| v.iter().find(|e| e["id"] == id))
            .context("version introuvable chez Mojang")?;
        net::download(&client, entry["url"].as_str().unwrap_or_default(), &vpath, entry["sha1"].as_str())?;
    }
    let v = read_json(&vpath)?;

    progress.step("Téléchargement du jeu…");
    let cj = &v["downloads"]["client"];
    net::download(
        &client,
        cj["url"].as_str().unwrap_or_default(),
        &root.join("versions").join(id).join(format!("{id}.jar")),
        cj["sha1"].as_str(),
    )?;

    progress.step("Téléchargement des bibliothèques…");
    let jobs = libraries(&v, root)
        .into_iter()
        .filter_map(|l| l.url.map(|u| net::Job { url: u, dest: l.path, sha1: l.sha1 }))
        .collect();
    net::download_all(jobs, 8, progress)?;

    progress.step("Téléchargement des ressources (sons, textures)…");
    let ai = &v["assetIndex"];
    let ai_id = ai["id"].as_str().unwrap_or("17");
    let ai_path = root.join("assets").join("indexes").join(format!("{ai_id}.json"));
    net::download(&client, ai["url"].as_str().unwrap_or_default(), &ai_path, ai["sha1"].as_str())?;
    let index = read_json(&ai_path)?;
    let mut jobs = vec![];
    let mut seen = HashSet::new();
    for (_, o) in index["objects"].as_object().into_iter().flatten() {
        let Some(h) = o["hash"].as_str() else { continue };
        if !seen.insert(h.to_string()) {
            continue;
        }
        jobs.push(net::Job {
            url: format!("{ASSETS_URL}/{}/{h}", &h[..2]),
            dest: root.join("assets").join("objects").join(&h[..2]).join(h),
            sha1: Some(h.to_string()),
        });
    }
    net::download_all(jobs, 16, progress)?;
    Ok(v)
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

/// Prépare tout le jeu dans le dossier du launcher (%APPDATA%\.citizen).
pub fn prepare(progress: &Progress, java_console: &Path) -> Result<()> {
    let root = config::root_dir();
    install_vanilla(&root, progress)?;
    if !version_json_path(&root, config::NEOFORGE_VERSION_ID).is_file() {
        run_neoforge_installer(&root, java_console, progress)?;
    }
    let nf = read_json(&version_json_path(&root, config::NEOFORGE_VERSION_ID))?;
    progress.step("Vérification des bibliothèques NeoForge…");
    let mut missing = vec![];
    let mut jobs = vec![];
    for l in libraries(&nf, &root) {
        match l.url {
            Some(u) => jobs.push(net::Job { url: u, dest: l.path, sha1: l.sha1 }),
            None if !l.path.is_file() => missing.push(l.name),
            None => {}
        }
    }
    net::download_all(jobs, 8, progress)?;
    if !missing.is_empty() {
        // Fichiers générés manquants : on relance l'installateur.
        run_neoforge_installer(&root, java_console, progress)?;
    }
    Ok(())
}

/// Classpath : bibliothèques NeoForge d'abord, puis vanilla (sans doublons), puis le jar du jeu.
fn classpath(root: &Path, child: &Value, parent: &Value, parent_id: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut cp = vec![];
    for l in libraries(child, root).into_iter().chain(libraries(parent, root)) {
        if seen.insert(lib_key(&l.name)) {
            let s = l.path.to_string_lossy().to_string();
            if !cp.contains(&s) {
                cp.push(s);
            }
        }
    }
    cp.push(root.join("versions").join(parent_id).join(format!("{parent_id}.jar")).to_string_lossy().to_string());
    cp
}

/// Vérifie que tous les fichiers nécessaires au lancement sont présents (utilisé par les tests CI).
pub fn missing_files() -> Result<Vec<String>> {
    let root = config::root_dir();
    let child = read_json(&version_json_path(&root, config::NEOFORGE_VERSION_ID))?;
    let parent_id = child["inheritsFrom"].as_str().unwrap_or(config::MC_VERSION).to_string();
    let parent = read_json(&version_json_path(&root, &parent_id))?;
    Ok(classpath(&root, &child, &parent, &parent_id).into_iter().filter(|p| !Path::new(p).is_file()).collect())
}

pub struct LaunchAccount {
    pub name: String,
    pub uuid: String,
    pub access_token: String,
    pub xuid: String,
}

fn arg_values(v: &Value, out: &mut Vec<String>) {
    for a in v.as_array().into_iter().flatten() {
        if let Some(s) = a.as_str() {
            out.push(s.to_string());
        } else if rules_allow(a) {
            match &a["value"] {
                Value::String(s) => out.push(s.clone()),
                Value::Array(arr) => out.extend(arr.iter().filter_map(|x| x.as_str().map(String::from))),
                _ => {}
            }
        }
    }
}

/// Construit la commande et lance Minecraft NeoForge.
pub fn launch(account: &LaunchAccount, ram_mb: u32, java_gui: &Path, progress: &Progress) -> Result<Child> {
    let root = config::root_dir();
    let game = config::game_dir();
    std::fs::create_dir_all(game.join("mods"))?;
    let child = read_json(&version_json_path(&root, config::NEOFORGE_VERSION_ID))?;
    let parent_id = child["inheritsFrom"].as_str().unwrap_or(config::MC_VERSION).to_string();
    let parent = read_json(&version_json_path(&root, &parent_id))?;

    let cp: Vec<String> = classpath(&root, &child, &parent, &parent_id);

    let natives = root.join("natives").join(&parent_id);
    std::fs::create_dir_all(&natives)?;
    let assets_index = parent["assetIndex"]["id"].as_str().unwrap_or("17").to_string();

    let vars: HashMap<&str, String> = HashMap::from([
        ("auth_player_name", account.name.clone()),
        ("version_name", config::NEOFORGE_VERSION_ID.to_string()),
        ("game_directory", game.to_string_lossy().to_string()),
        ("assets_root", root.join("assets").to_string_lossy().to_string()),
        ("assets_index_name", assets_index),
        ("auth_uuid", account.uuid.clone()),
        ("auth_access_token", account.access_token.clone()),
        ("clientid", config::MS_CLIENT_ID.to_string()),
        ("auth_xuid", account.xuid.clone()),
        ("user_type", "msa".to_string()),
        ("version_type", "release".to_string()),
        ("natives_directory", natives.to_string_lossy().to_string()),
        ("launcher_name", "CitizenLauncher".to_string()),
        ("launcher_version", env!("CARGO_PKG_VERSION").to_string()),
        ("classpath", cp.join(sep())),
        ("library_directory", root.join("libraries").to_string_lossy().to_string()),
        ("classpath_separator", sep().to_string()),
        ("user_properties", "{}".to_string()),
    ]);
    let subst = |s: &str| {
        let mut r = s.to_string();
        for (k, v) in &vars {
            r = r.replace(&format!("${{{k}}}"), v);
        }
        r
    };

    let mut jvm = vec![];
    arg_values(&parent["arguments"]["jvm"], &mut jvm);
    arg_values(&child["arguments"]["jvm"], &mut jvm);
    let mut gameargs = vec![];
    arg_values(&parent["arguments"]["game"], &mut gameargs);
    arg_values(&child["arguments"]["game"], &mut gameargs);

    let main = child["mainClass"].as_str().or(parent["mainClass"].as_str()).context("mainClass absente")?;

    let mut cmd = Command::new(java_gui);
    cmd.arg(format!("-Xmx{ram_mb}M"))
        .arg(format!("-Xms{}M", (ram_mb / 2).max(1024)))
        .arg("-XX:+UseG1GC")
        .arg("-Dfile.encoding=UTF-8");
    for a in &jvm {
        cmd.arg(subst(a));
    }
    cmd.arg(main);
    for a in &gameargs {
        cmd.arg(subst(a));
    }
    // Connexion directe au serveur Citizen.
    cmd.arg("--quickPlayMultiplayer").arg(config::SERVER_ADDRESS);
    cmd.current_dir(&game);
    let log = std::fs::File::create(config::root_dir().join("dernier-lancement.log"))?;
    cmd.stdout(Stdio::from(log.try_clone()?)).stderr(Stdio::from(log));
    hide_window(&mut cmd);
    progress.step("Lancement de Minecraft…");
    cmd.spawn().context("impossible de démarrer Java")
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
