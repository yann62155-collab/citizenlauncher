//! Moteur de mise à jour d'une instance à partir d'un manifeste :
//! comparaison avec les fichiers locaux (SHA-256), téléchargements en parallèle avec reprise,
//! sauvegarde de tout fichier remplacé ou retiré, journal, retour à la version précédente.
//!
//! Règle d'or : seuls les fichiers installés par le launcher sont remplacés ou retirés.
//! Les fichiers personnels du joueur ne sont jamais touchés sans son accord.

use crate::{net, remote, Progress};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct FileEntry {
    /// Chemin dans le dossier de jeu de l'instance, ex. "mods/monmod.jar".
    pub path: String,
    pub url: String,
    #[serde(default)]
    pub size: u64,
    pub sha256: String,
    #[serde(default)]
    pub optional: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Manifest {
    pub id: String,
    pub version: String,
    pub minecraft: String,
    pub neoforge: String,
    #[serde(default)]
    pub managed_dirs: Vec<String>,
    #[serde(default)]
    pub files: Vec<FileEntry>,
    /// Mise à jour obligatoire, même si le joueur a coupé les mises à jour automatiques.
    #[serde(default)]
    pub force: bool,
    /// Fichiers retirés depuis le panneau : enlevés chez le joueur, même s'ils n'ont pas été posés par le launcher.
    #[serde(default)]
    pub removed: Vec<String>,
    /// Manifeste de secours (panneau injoignable, aucune copie) : on ne touche à rien.
    #[serde(skip)]
    pub offline: bool,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct State {
    #[serde(default)]
    pub version: String,
    /// Fichiers installés par le launcher : chemin -> sha256.
    #[serde(default)]
    pub files: BTreeMap<String, String>,
    /// Le joueur est revenu à une version précédente : pas de mise à jour automatique.
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub updated_at: String,
}

#[derive(Debug, Default, Clone)]
pub struct Report {
    pub version: String,
    pub added: usize,
    pub updated: usize,
    pub removed: usize,
    pub unchanged: usize,
}

fn meta_dir(game: &Path) -> PathBuf {
    game.join(".citizen")
}

pub fn load_state(game: &Path) -> State {
    std::fs::read_to_string(meta_dir(game).join("etat.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_state(game: &Path, s: &State) -> Result<()> {
    std::fs::create_dir_all(meta_dir(game))?;
    std::fs::write(meta_dir(game).join("etat.json"), serde_json::to_string_pretty(s)?)?;
    Ok(())
}

/// Ajoute une ligne horodatée au journal des mises à jour de l'instance.
pub fn log(game: &Path, line: &str) {
    let _ = std::fs::create_dir_all(meta_dir(game));
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(meta_dir(game).join("journal.log")) {
        let _ = writeln!(f, "[{}] {line}", crate::targets::now_iso());
    }
}

pub fn journal(game: &Path) -> String {
    std::fs::read_to_string(meta_dir(game).join("journal.log")).unwrap_or_default()
}

pub fn sha256_file(p: &Path) -> Option<String> {
    let mut f = std::fs::File::open(p).ok()?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = f.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Some(hex::encode(h.finalize()))
}

/// Refuse les chemins qui sortent de l'instance (« .. », chemins absolus).
fn safe_join(game: &Path, rel: &str) -> Result<PathBuf> {
    let p = Path::new(rel);
    if rel.is_empty() || p.components().any(|c| !matches!(c, Component::Normal(_))) {
        bail!("chemin refusé dans le manifeste : {rel}");
    }
    Ok(game.join(p))
}

/// Cache des empreintes (taille + date -> sha256) pour ne pas tout relire à chaque lancement.
struct HashCache {
    path: PathBuf,
    map: HashMap<String, String>,
}
impl HashCache {
    fn open(game: &Path) -> Self {
        let path = meta_dir(game).join("empreintes.json");
        let map = std::fs::read_to_string(&path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        Self { path, map }
    }
    fn sha(&mut self, p: &Path) -> Option<String> {
        let m = std::fs::metadata(p).ok()?;
        if !m.is_file() {
            return None;
        }
        let mt = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis();
        let key = format!("{}|{}|{}", p.display(), m.len(), mt);
        if let Some(s) = self.map.get(&key) {
            return Some(s.clone());
        }
        let s = sha256_file(p)?;
        self.map.insert(key, s.clone());
        Some(s)
    }
    fn save(&self) {
        let _ = std::fs::create_dir_all(self.path.parent().unwrap());
        let _ = std::fs::write(&self.path, serde_json::to_string(&self.map).unwrap_or_default());
    }
}

/// Télécharge avec reprise (.part + en-tête Range) et vérifie le SHA-256.
pub fn download_resumable(client: &reqwest::blocking::Client, url: &str, dest: &Path, sha256: &str) -> Result<()> {
    if let Some(p) = dest.parent() {
        std::fs::create_dir_all(p)?;
    }
    let part = PathBuf::from(format!("{}.part", dest.display()));
    for attempt in 0..3 {
        if attempt > 0 {
            std::thread::sleep(std::time::Duration::from_secs(2));
        }
        let have = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
        let mut req = client.get(url);
        if have > 0 {
            req = req.header(reqwest::header::RANGE, format!("bytes={have}-"));
        }
        let mut r = match req.send() {
            Ok(r) => r,
            Err(_) => continue,
        };
        let resumed = r.status().as_u16() == 206;
        if !r.status().is_success() {
            if r.status().as_u16() == 416 {
                let _ = std::fs::remove_file(&part);
                continue;
            }
            bail!("{url} a répondu {}", r.status());
        }
        let mut f = if resumed {
            std::fs::OpenOptions::new().append(true).open(&part)?
        } else {
            std::fs::File::create(&part)?
        };
        let mut buf = vec![0u8; 1 << 16];
        let mut broken = false;
        loop {
            match r.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => f.write_all(&buf[..n])?,
                Err(_) => {
                    broken = true; // connexion coupée : on reprendra où on en était
                    break;
                }
            }
        }
        drop(f);
        if broken {
            continue;
        }
        match sha256_file(&part) {
            Some(s) if s.eq_ignore_ascii_case(sha256) => {
                let _ = std::fs::remove_file(dest);
                std::fs::rename(&part, dest)?;
                return Ok(());
            }
            _ => {
                let _ = std::fs::remove_file(&part); // corrompu : on recommence de zéro
            }
        }
    }
    bail!("téléchargement impossible ou fichier corrompu : {url}")
}

/// Sauvegarde un fichier (déplacement) dans .citizen/sauvegardes/<version>/<chemin>.
fn backup(game: &Path, backup_dir: &Path, rel: &str) -> Result<()> {
    let src = game.join(rel);
    if !src.exists() {
        return Ok(());
    }
    let dst = backup_dir.join(rel);
    std::fs::create_dir_all(dst.parent().unwrap())?;
    let _ = std::fs::remove_file(&dst);
    if std::fs::rename(&src, &dst).is_err() {
        std::fs::copy(&src, &dst)?;
        std::fs::remove_file(&src)?;
    }
    Ok(())
}

/// Horodatage triable et unique (nanosecondes) pour nommer les sauvegardes.
fn stamp() -> String {
    let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    format!("{n:024}")
}

fn backups_root(game: &Path) -> PathBuf {
    meta_dir(game).join("sauvegardes")
}

pub struct Options {
    /// Retirer aussi (en les sauvegardant) les fichiers non suivis des dossiers gérés
    /// qui ne sont pas dans le manifeste. Seulement avec l'accord du joueur.
    pub clean_untracked: bool,
    pub threads: usize,
}
impl Default for Options {
    fn default() -> Self {
        Self { clean_untracked: false, threads: 4 }
    }
}

/// Fichiers du manifeste absents ou différents sur le disque.
pub fn verify(game: &Path, m: &Manifest) -> Vec<String> {
    let mut cache = HashCache::open(game);
    let bad = m
        .files
        .iter()
        .filter(|f| !f.optional)
        .filter(|f| match safe_join(game, &f.path) {
            Ok(p) => cache.sha(&p).map(|s| !s.eq_ignore_ascii_case(&f.sha256)).unwrap_or(true),
            Err(_) => true,
        })
        .map(|f| f.path.clone())
        .collect();
    cache.save();
    bad
}

/// Fichiers non suivis présents dans les dossiers gérés et absents du manifeste.
pub fn untracked(game: &Path, m: &Manifest) -> Vec<String> {
    let st = load_state(game);
    let wanted: std::collections::HashSet<&str> = m.files.iter().map(|f| f.path.as_str()).collect();
    let mut out = vec![];
    for d in &m.managed_dirs {
        for e in std::fs::read_dir(game.join(d)).into_iter().flatten().flatten() {
            if !e.path().is_file() {
                continue;
            }
            let rel = format!("{d}/{}", e.file_name().to_string_lossy());
            if !wanted.contains(rel.as_str()) && !st.files.contains_key(&rel) && !rel.ends_with(".part") {
                out.push(rel);
            }
        }
    }
    out
}

/// Fichiers à enlever même s'ils ne viennent pas du launcher : ceux retirés depuis le panneau,
/// et les anciennes versions d'un mod publié (deux versions du même mod font planter le jeu).
pub fn obsolete(game: &Path, m: &Manifest) -> Vec<String> {
    let wanted: std::collections::HashSet<&str> = m.files.iter().map(|f| f.path.as_str()).collect();
    let stems: std::collections::HashSet<String> = m
        .files
        .iter()
        .filter(|f| f.path.starts_with("mods/"))
        .map(|f| mod_stem(&f.path[5..]))
        .filter(|s| !s.is_empty())
        .collect();
    let removed: std::collections::HashSet<String> = m.removed.iter().map(|r| r.replace('\\', "/").to_lowercase()).collect();
    let mut out = vec![];
    for d in &m.managed_dirs {
        for e in std::fs::read_dir(game.join(d)).into_iter().flatten().flatten() {
            if !e.path().is_file() {
                continue;
            }
            let name = e.file_name().to_string_lossy().to_string();
            let rel = format!("{d}/{name}");
            if wanted.contains(rel.as_str()) || rel.ends_with(".part") {
                continue;
            }
            let old_version = d == "mods" && name.to_lowercase().ends_with(".jar") && stems.contains(&mod_stem(&name));
            if removed.contains(&rel.to_lowercase()) || old_version {
                out.push(rel);
            }
        }
    }
    out
}

/// Met l'instance au niveau du manifeste.
pub fn sync(game: &Path, m: &Manifest, opts: &Options, progress: &Progress) -> Result<Report> {
    std::fs::create_dir_all(game)?;
    if m.offline {
        log(game, "panneau des mods injoignable : fichiers laissés tels quels");
        return Ok(Report { version: load_state(game).version, ..Default::default() });
    }
    let mut st = load_state(game);
    let mut cache = HashCache::open(game);
    let prev_version = if st.version.is_empty() { "initiale".to_string() } else { st.version.clone() };
    let backup_dir = backups_root(game).join(format!("{prev_version}__{}", stamp()));
    let mut report = Report { version: m.version.clone(), ..Default::default() };

    progress.step("Vérification des fichiers…");
    let mut todo: Vec<FileEntry> = vec![];
    let mut replaced: Vec<String> = vec![];
    for f in &m.files {
        let p = safe_join(game, &f.path)?;
        match cache.sha(&p) {
            Some(s) if s.eq_ignore_ascii_case(&f.sha256) => {
                report.unchanged += 1;
                st.files.insert(f.path.clone(), f.sha256.to_lowercase());
            }
            Some(_) => {
                // Fichier présent mais différent : on le remplace seulement s'il vient du launcher,
                // sinon on le garde de côté (sauvegarde) avant de poser la bonne version.
                replaced.push(f.path.clone());
                todo.push(f.clone());
            }
            None => todo.push(f.clone()),
        }
    }
    cache.save();

    // Retraits : fichiers installés par le launcher qui ne sont plus dans le manifeste.
    let wanted: std::collections::HashSet<String> = m.files.iter().map(|f| f.path.clone()).collect();
    let mut to_remove: Vec<String> = st.files.keys().filter(|k| !wanted.contains(*k)).cloned().collect();
    if opts.clean_untracked {
        to_remove.extend(untracked(game, m));
    }
    for r in obsolete(game, m) {
        if !to_remove.contains(&r) {
            to_remove.push(r);
        }
    }

    // Saving the previous state alongside the backup allows rollback.
    if !todo.is_empty() || !to_remove.is_empty() {
        std::fs::create_dir_all(&backup_dir)?;
        std::fs::write(backup_dir.join("etat.json"), serde_json::to_string_pretty(&st)?)?;
    }
    for rel in &to_remove {
        backup(game, &backup_dir, rel)?;
        st.files.remove(rel);
        report.removed += 1;
        log(game, &format!("retiré (sauvegardé) : {rel}"));
    }
    for rel in &replaced {
        backup(game, &backup_dir, rel)?;
    }

    if !todo.is_empty() {
        progress.step(format!("Téléchargement des fichiers ({})…", todo.len()));
        progress.set_total(todo.len() as u64);
        let queue = Arc::new(Mutex::new(todo.clone()));
        let errors: Arc<Mutex<Vec<String>>> = Arc::default();
        let done: Arc<Mutex<Vec<FileEntry>>> = Arc::default();
        let mut hs = vec![];
        for _ in 0..opts.threads.max(1) {
            let (q, e, d, p, game) = (queue.clone(), errors.clone(), done.clone(), progress.clone(), game.to_path_buf());
            hs.push(std::thread::spawn(move || {
                let c = net::client();
                loop {
                    let job = q.lock().unwrap().pop();
                    let Some(f) = job else { break };
                    let dest = game.join(&f.path);
                    match download_resumable(&c, &f.url, &dest, &f.sha256) {
                        Ok(()) => d.lock().unwrap().push(f),
                        Err(err) if f.optional => p.log(format!("facultatif ignoré : {} ({err:#})", f.path)),
                        Err(err) => e.lock().unwrap().push(format!("{} : {err:#}", f.path)),
                    }
                    p.inc(1);
                }
            }));
        }
        for h in hs {
            let _ = h.join();
        }
        for f in done.lock().unwrap().iter() {
            if replaced.contains(&f.path) {
                report.updated += 1;
                log(game, &format!("mis à jour : {}", f.path));
            } else {
                report.added += 1;
                log(game, &format!("ajouté : {}", f.path));
            }
            st.files.insert(f.path.clone(), f.sha256.to_lowercase());
        }
        let errors = errors.lock().unwrap();
        if !errors.is_empty() {
            save_state(game, &st)?;
            log(game, &format!("ÉCHEC : {} fichier(s) : {}", errors.len(), errors.join(" ; ")));
            bail!("{} fichier(s) n'ont pas pu être téléchargés (relance pour reprendre). Premier : {}", errors.len(), errors[0]);
        }
    }

    st.version = m.version.clone();
    st.pinned = false;
    st.updated_at = crate::targets::now_iso();
    save_state(game, &st)?;
    log(
        game,
        &format!(
            "version {} : {} ajouté(s), {} mis à jour, {} retiré(s), {} inchangé(s)",
            m.version, report.added, report.updated, report.removed, report.unchanged
        ),
    );
    Ok(report)
}

/// Sauvegardes disponibles, de la plus récente à la plus ancienne (nom du dossier).
pub fn backups(game: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(backups_root(game))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().join("etat.json").is_file())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    v.sort_by(|a, b| b.split("__").nth(1).cmp(&a.split("__").nth(1)));
    v
}

/// Revient à l'état enregistré dans la sauvegarde la plus récente. Les fichiers de la version
/// actuelle sont eux-mêmes sauvegardés (on peut revenir en avant avec « Mettre à jour »).
pub fn rollback(game: &Path) -> Result<String> {
    let name = backups(game).into_iter().next().context("aucune version précédente sauvegardée")?;
    let dir = backups_root(game).join(&name);
    let prev: State = serde_json::from_str(&std::fs::read_to_string(dir.join("etat.json"))?)?;
    let cur = load_state(game);
    let undo_dir = backups_root(game).join(format!("annulation-{}__{}", cur.version, stamp()));
    std::fs::create_dir_all(&undo_dir)?;
    // Fichiers de la version actuelle qui n'existaient pas (ou différaient) avant : mis de côté.
    for (rel, sha) in &cur.files {
        if prev.files.get(rel) != Some(sha) {
            backup(game, &undo_dir, rel)?;
        }
    }
    // Restauration des fichiers sauvegardés.
    for rel in prev.files.keys() {
        let src = dir.join(rel);
        if src.is_file() {
            let dst = safe_join(game, rel)?;
            std::fs::create_dir_all(dst.parent().unwrap())?;
            std::fs::copy(&src, &dst)?;
        }
    }
    let mut restored = prev.clone();
    restored.pinned = true;
    save_state(game, &restored)?;
    let _ = std::fs::remove_dir_all(&dir);
    log(game, &format!("retour à la version {} (mises à jour automatiques en pause)", prev.version));
    Ok(prev.version)
}

/// Manifeste complet d'un serveur : fichier JSON publié + mods servis par Citizen Updater.
pub fn fetch_manifest(server: &remote::ServerDef) -> Result<Manifest> {
    let cache = crate::config::root_dir().join("cache").join(format!("manifeste-{}.json", server.id));
    let mut m: Manifest = match remote::fetch_text(&server.manifest).and_then(|t| Ok(serde_json::from_str::<Manifest>(&t)?)) {
        Ok(m) => {
            let _ = std::fs::create_dir_all(cache.parent().unwrap());
            let _ = std::fs::write(&cache, serde_json::to_string_pretty(&m)?);
            m
        }
        Err(_) => match std::fs::read_to_string(&cache).ok().and_then(|s| serde_json::from_str(&s).ok()) {
            Some(m) => m,
            // Jamais reçu : versions par défaut, aucun fichier, et surtout aucun retrait.
            None => Manifest {
                id: server.id.clone(),
                version: String::new(),
                minecraft: crate::config::MC_VERSION.into(),
                neoforge: if server.neoforge.is_empty() { crate::config::NEOFORGE_VERSION.into() } else { server.neoforge.clone() },
                managed_dirs: vec![],
                files: vec![],
                force: false,
                removed: vec![],
                offline: true,
            },
        },
    };
    if !server.neoforge.trim().is_empty() {
        m.neoforge = server.neoforge.trim().to_string();
    }
    if let Some(src) = &server.source {
        if src.kind == "updater" && !src.host.is_empty() {
            let base = format!("http://{}:{}", src.host, src.port);
            let listing = remote::fetch_text(&format!("{base}/manifest")).context("le serveur de mods ne répond pas")?;
            let mut h = Sha256::new();
            h.update(listing.as_bytes());
            for line in listing.lines() {
                let p: Vec<&str> = line.trim().split('\t').collect();
                if p.len() != 3 || !p[2].ends_with(".jar") || p[2].contains(['/', '\\']) || p[2].contains("..") {
                    continue;
                }
                if p[2].to_lowercase().starts_with("citizenupdater") {
                    continue;
                }
                // Le panneau est prioritaire : si un mod du même nom (autre version) y est publié,
                // on n'ajoute pas celui du dossier mods du serveur (sinon deux versions du même mod).
                let stem = mod_stem(p[2]);
                if !stem.is_empty() && m.files.iter().any(|f| f.path.starts_with("mods/") && mod_stem(&f.path[5..]) == stem && f.path != format!("mods/{}", p[2])) {
                    continue;
                }
                let path = format!("mods/{}", p[2]);
                // Retiré depuis le panneau : il ne revient pas par le dossier mods du serveur.
                if m.removed.iter().any(|r| r.eq_ignore_ascii_case(&path)) {
                    continue;
                }
                m.files.retain(|f| f.path != path);
                m.files.push(FileEntry {
                    path,
                    url: format!("{base}/file/{}", urlencode(p[2])),
                    size: p[1].parse().unwrap_or(0),
                    sha256: p[0].to_lowercase(),
                    optional: false,
                });
            }
            m.version = format!("{}+{}", m.version, &hex::encode(h.finalize())[..8]);
            if !m.managed_dirs.iter().any(|d| d == "mods") {
                m.managed_dirs.push("mods".into());
            }
        }
    }
    Ok(m)
}

/// Nom d'un mod sans sa version : « citizenadmin-0.3.2.jar » -> « citizenadmin »,
/// « FarmersDelight-1.21.1-1.2.9.jar » -> « farmersdelight ».
pub fn mod_stem(file: &str) -> String {
    let base = file.trim_end_matches(".jar").to_lowercase();
    let b = base.as_bytes();
    let mut end = base.len();
    for i in 1..b.len() {
        if matches!(b[i - 1], b'-' | b'_' | b' ' | b'+') && (b[i].is_ascii_digit() || (b[i] == b'v' && b.get(i + 1).map(|c| c.is_ascii_digit()).unwrap_or(false))) {
            end = i - 1;
            break;
        }
    }
    base[..end].trim_end_matches(['-', '_', ' ']).to_string()
}

/// Fichiers du manifeste qui sont deux versions du même mod (à retirer d'un côté).
pub fn duplicate_mods(m: &Manifest) -> Vec<(String, String)> {
    let mut seen: std::collections::HashMap<String, String> = Default::default();
    let mut out = vec![];
    for f in m.files.iter().filter(|f| f.path.starts_with("mods/")) {
        let st = mod_stem(&f.path[5..]);
        if st.is_empty() {
            continue;
        }
        if let Some(prev) = seen.insert(st, f.path.clone()) {
            out.push((prev, f.path.clone()));
        }
    }
    out
}

fn urlencode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chemins_refuses() {
        let g = Path::new("/tmp/x");
        assert!(safe_join(g, "../a").is_err());
        assert!(safe_join(g, "/etc/passwd").is_err());
        assert!(safe_join(g, "mods/a.jar").is_ok());
        assert_eq!(urlencode("a b+é.jar"), "a%20b%2B%C3%A9.jar");
        assert_eq!(mod_stem("citizenadmin-0.3.2.jar"), "citizenadmin");
        assert_eq!(mod_stem("FarmersDelight-1.21.1-1.2.9.jar"), "farmersdelight");
        assert_eq!(mod_stem("EternalNether-v21.1.3-1.21.1-NeoForge.jar"), "eternalnether");
        assert_eq!(mod_stem("Luminous Nether V1.3.4 - NeoForge 1.21.1.jar"), "luminous nether");
        assert_eq!(mod_stem("croptopia_1.21.1_NEO-FORGE-4.2.1.jar"), "croptopia");
        assert_eq!(mod_stem("citizenmap.jar"), "citizenmap");
        assert_eq!(mod_stem("worldedit-mod-7.3.8 (1).jar"), "worldedit-mod");
    }
}
