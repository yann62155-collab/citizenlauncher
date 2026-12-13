//! Prism Launcher portable intégré au Launcher Citizen (%APPDATA%\.citizen\prism).
//! Il reste invisible : le launcher le règle, lance le jeu et gère les comptes lui-même.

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

/// Réglages imposés à chaque démarrage : le moteur reste invisible pour le joueur
/// (pas de console, pas de fenêtre après le lancement, pas de mise à jour propre).
const ENFORCED: &[(&str, &str)] = &[
    ("Language", "fr"),
    ("IgnoreJavaWizard", "true"),
    ("AutomaticJavaSwitch", "true"),
    ("AutomaticJavaDownload", "true"),
    ("ShowConsole", "false"),
    ("AutoCloseConsole", "true"),
    ("ShowConsoleOnError", "false"),
    ("CloseAfterLaunch", "true"),
    ("QuitAfterGameStop", "true"),
    ("AutoUpdate", "false"),
    ("TheCat", "false"),
    ("ApplicationTheme", "dark"),
];

/// Écrit les réglages imposés en gardant le reste du fichier.
pub fn merge_cfg(existing: &str, java: &str) -> String {
    let mut lines: Vec<String> = existing.lines().map(String::from).collect();
    if !lines.iter().any(|l| l.trim() == "[General]") {
        lines.insert(0, "[General]".into());
    }
    let mut set = |k: &str, v: &str, force: bool| {
        let prefix = format!("{k}=");
        match lines.iter().position(|l| l.starts_with(&prefix)) {
            Some(i) if force => lines[i] = format!("{k}={v}"),
            Some(_) => {}
            None => {
                let at = lines.iter().position(|l| l.trim() == "[General]").map(|i| i + 1).unwrap_or(lines.len());
                lines.insert(at, format!("{k}={v}"));
            }
        }
    };
    for (k, v) in ENFORCED {
        set(k, v, true);
    }
    set("JavaPath", java, false);
    set("MaxMemAlloc", &config::RAM_DEFAULT_MB.to_string(), false);
    set("MinMemAlloc", "2048", false);
    lines.join("\n") + "\n"
}

fn configure(home: &Path, progress: &Progress) -> Result<()> {
    let cfg = home.join("prismlauncher.cfg");
    let java = java::ensure_java(progress, true)?;
    let existing = std::fs::read_to_string(&cfg).unwrap_or_default();
    let merged = merge_cfg(&existing, &java.display().to_string().replace('\\', "/"));
    if merged != existing {
        std::fs::write(&cfg, merged)?;
    }
    Ok(())
}

/// Lance une instance sans afficher le moteur. Le processus reste ouvert tant que le jeu tourne.
pub fn launch(exe: &Path, instance: &str, address: &str) -> Result<std::process::Child> {
    let mut c = std::process::Command::new(exe);
    c.current_dir(exe.parent().unwrap()).args(["--launch", instance]);
    if !address.is_empty() {
        c.args(["--server", address]);
    }
    c.spawn().context("impossible de démarrer le jeu")
}

/// Ouvre uniquement le temps de la connexion Microsoft ; le launcher le referme dès que le compte est ajouté.
pub fn open_login(exe: &Path) -> Result<std::process::Child> {
    std::process::Command::new(exe).current_dir(exe.parent().unwrap()).spawn().context("impossible d'ouvrir la connexion Microsoft")
}

// ---------- Comptes (accounts.json), gérés depuis le launcher ----------

#[derive(Clone, Debug, PartialEq)]
pub struct Account {
    pub name: String,
    pub id: String,
    pub active: bool,
}

fn accounts_path() -> Option<PathBuf> {
    Some(installed()?.parent()?.join("accounts.json"))
}

pub fn parse_accounts(text: &str) -> Vec<Account> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(text) else { return vec![] };
    let list = v["accounts"].as_array().cloned().unwrap_or_default();
    let mut out: Vec<Account> = list
        .iter()
        .filter_map(|a| {
            Some(Account {
                name: a["profile"]["name"].as_str()?.to_string(),
                id: a["profile"]["id"].as_str().unwrap_or_default().to_string(),
                active: a["active"].as_bool() == Some(true),
            })
        })
        .collect();
    if !out.is_empty() && !out.iter().any(|a| a.active) {
        out[0].active = true;
    }
    out
}

pub fn accounts() -> Vec<Account> {
    accounts_path().and_then(|p| std::fs::read_to_string(p).ok()).map(|t| parse_accounts(&t)).unwrap_or_default()
}

/// Modifie la liste des comptes (choisir le compte actif ou en retirer un).
pub fn edit_accounts(text: &str, use_id: Option<&str>, remove_id: Option<&str>) -> Result<String> {
    let mut v: serde_json::Value = serde_json::from_str(text)?;
    let list = v["accounts"].as_array_mut().context("fichier de comptes invalide")?;
    if let Some(r) = remove_id {
        list.retain(|a| a["profile"]["id"].as_str() != Some(r));
    }
    if let Some(u) = use_id {
        for a in list.iter_mut() {
            let on = a["profile"]["id"].as_str() == Some(u);
            if on {
                a["active"] = serde_json::Value::Bool(true);
            } else if let Some(o) = a.as_object_mut() {
                o.remove("active");
            }
        }
    }
    Ok(serde_json::to_string_pretty(&v)?)
}

pub fn set_account(use_id: Option<&str>, remove_id: Option<&str>) -> Result<()> {
    let p = accounts_path().context("aucun compte")?;
    let text = std::fs::read_to_string(&p)?;
    std::fs::write(&p, edit_accounts(&text, use_id, remove_id)?)?;
    Ok(())
}

/// Connexion Microsoft pilotée par le launcher : ouvre la fenêtre de connexion,
/// attend qu'un nouveau compte apparaisse, puis la referme.
pub fn login_flow(progress: &Progress) -> Result<Account> {
    let exe = ensure(progress)?;
    let before: Vec<String> = accounts().into_iter().map(|a| a.id).collect();
    progress.step("Connexion Microsoft : suis les étapes dans la fenêtre qui vient de s'ouvrir…");
    let mut child = open_login(&exe)?;
    let start = std::time::Instant::now();
    loop {
        std::thread::sleep(std::time::Duration::from_millis(800));
        if let Some(new) = accounts().into_iter().find(|a| !before.contains(&a.id)) {
            std::thread::sleep(std::time::Duration::from_millis(1500)); // laisse le temps d'écrire le fichier
            let _ = child.kill();
            let _ = child.wait();
            let _ = set_account(Some(&new.id), None);
            return Ok(new);
        }
        if let Ok(Some(_)) = child.try_wait() {
            anyhow::bail!("connexion Microsoft annulée");
        }
        if start.elapsed() > std::time::Duration::from_secs(900) {
            let _ = child.kill();
            anyhow::bail!("connexion Microsoft trop longue, réessaie");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reglages_imposes() {
        let old = "[General]\nLanguage=en\nShowConsole=true\nJavaPath=C:/perso/java.exe\nCustomKey=1\n";
        let m = merge_cfg(old, "C:/x/java.exe");
        assert!(m.contains("Language=fr") && m.contains("ShowConsole=false") && m.contains("QuitAfterGameStop=true"));
        assert!(m.contains("JavaPath=C:/perso/java.exe") && m.contains("CustomKey=1"));
        assert_eq!(merge_cfg(&m, "C:/x/java.exe"), m);
        assert!(merge_cfg("", "C:/x/java.exe").starts_with("[General]\n"));
    }

    #[test]
    fn comptes() {
        let t = r#"{"accounts":[{"profile":{"name":"A","id":"1"}},{"active":true,"profile":{"name":"B","id":"2"}}],"formatVersion":3}"#;
        let a = parse_accounts(t);
        assert_eq!(a.len(), 2);
        assert!(a[1].active && !a[0].active);
        let t2 = edit_accounts(t, Some("1"), None).unwrap();
        let a2 = parse_accounts(&t2);
        assert!(a2[0].active && !a2[1].active);
        let t3 = edit_accounts(&t2, None, Some("1")).unwrap();
        let a3 = parse_accounts(&t3);
        assert_eq!(a3.len(), 1);
        assert!(a3[0].active);
        assert!(t3.contains("formatVersion"));
    }
}
