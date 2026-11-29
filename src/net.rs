//! Téléchargements (avec vérification SHA-1 et téléchargements en parallèle).

use crate::{config, Progress};
use anyhow::{bail, Context, Result};
use sha1::{Digest, Sha1};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub fn client() -> reqwest::blocking::Client {
    reqwest::blocking::Client::builder()
        .user_agent(config::USER_AGENT)
        .connect_timeout(Duration::from_secs(20))
        .timeout(Duration::from_secs(600))
        .build()
        .expect("client HTTP")
}

pub fn get_json(url: &str) -> Result<serde_json::Value> {
    let r = client().get(url).send().with_context(|| format!("connexion à {url}"))?;
    if !r.status().is_success() {
        bail!("{url} a répondu {}", r.status());
    }
    Ok(r.json()?)
}

pub fn sha1_file(path: &Path) -> Option<String> {
    let mut f = std::fs::File::open(path).ok()?;
    let mut h = Sha1::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = f.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Some(hex::encode(h.finalize()))
}

/// Le fichier existe déjà et (si on connaît le SHA-1) il est correct.
pub fn is_valid(path: &Path, sha1: Option<&str>) -> bool {
    if !path.is_file() {
        return false;
    }
    match sha1 {
        Some(s) if !s.is_empty() => sha1_file(path).map(|h| h.eq_ignore_ascii_case(s)).unwrap_or(false),
        _ => true,
    }
}

/// Télécharge `url` vers `dest` (fichier temporaire puis renommage).
pub fn download(client: &reqwest::blocking::Client, url: &str, dest: &Path, sha1: Option<&str>) -> Result<()> {
    if is_valid(dest, sha1) {
        return Ok(());
    }
    if let Some(p) = dest.parent() {
        std::fs::create_dir_all(p)?;
    }
    let mut last_err = None;
    for attempt in 0..3 {
        if attempt > 0 {
            std::thread::sleep(Duration::from_secs(2));
        }
        match download_once(client, url, dest, sha1) {
            Ok(()) => return Ok(()),
            Err(e) => last_err = Some(e),
        }
    }
    Err(last_err.unwrap())
}

fn download_once(client: &reqwest::blocking::Client, url: &str, dest: &Path, sha1: Option<&str>) -> Result<()> {
    let mut r = client.get(url).send().with_context(|| format!("téléchargement de {url}"))?;
    if !r.status().is_success() {
        bail!("{url} a répondu {}", r.status());
    }
    let tmp = dest.with_extension("part");
    {
        let mut f = std::fs::File::create(&tmp)?;
        let mut h = Sha1::new();
        let mut buf = [0u8; 65536];
        loop {
            let n = r.read(&mut buf)?;
            if n == 0 {
                break;
            }
            h.update(&buf[..n]);
            f.write_all(&buf[..n])?;
        }
        if let Some(s) = sha1 {
            if !s.is_empty() {
                let got = hex::encode(h.finalize());
                if !got.eq_ignore_ascii_case(s) {
                    let _ = std::fs::remove_file(&tmp);
                    bail!("fichier corrompu : {url}");
                }
            }
        }
    }
    let _ = std::fs::remove_file(dest);
    std::fs::rename(&tmp, dest)?;
    Ok(())
}

#[derive(Clone)]
pub struct Job {
    pub url: String,
    pub dest: PathBuf,
    pub sha1: Option<String>,
}

/// Télécharge une liste de fichiers avec plusieurs fils en parallèle.
pub fn download_all(jobs: Vec<Job>, threads: usize, progress: &Progress) -> Result<()> {
    let jobs: Vec<Job> = jobs
        .into_iter()
        .filter(|j| !is_valid(&j.dest, j.sha1.as_deref()))
        .collect();
    progress.set_total(jobs.len() as u64);
    if jobs.is_empty() {
        return Ok(());
    }
    let queue = Arc::new(Mutex::new(jobs));
    let errors: Arc<Mutex<Vec<String>>> = Arc::default();
    let mut handles = vec![];
    for _ in 0..threads.max(1) {
        let queue = queue.clone();
        let errors = errors.clone();
        let progress = progress.clone();
        handles.push(std::thread::spawn(move || {
            let c = client();
            loop {
                let job = queue.lock().unwrap().pop();
                let Some(job) = job else { break };
                if let Err(e) = download(&c, &job.url, &job.dest, job.sha1.as_deref()) {
                    errors.lock().unwrap().push(format!("{e:#}"));
                }
                progress.inc(1);
            }
        }));
    }
    for h in handles {
        let _ = h.join();
    }
    let errors = errors.lock().unwrap();
    if !errors.is_empty() {
        bail!("{} fichier(s) n'ont pas pu être téléchargés. Premier problème : {}", errors.len(), errors[0]);
    }
    Ok(())
}
