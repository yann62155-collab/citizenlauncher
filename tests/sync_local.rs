//! Test du moteur de mise à jour avec un petit serveur HTTP local (gère Range comme le panneau).
use citizen::sync::{self, FileEntry, Manifest, Options};
use citizen::Progress;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

fn sha(b: &[u8]) -> String {
    use sha2::Digest;
    hex::encode(sha2::Sha256::digest(b))
}

/// Serveur de fichiers minimal. `cut` : coupe la première réponse de ce fichier à mi-chemin.
fn serve(files: Arc<Mutex<HashMap<String, Vec<u8>>>>, cut: Arc<Mutex<Option<String>>>) -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let (files, cut) = (files.clone(), cut.clone());
            std::thread::spawn(move || {
                let mut r = BufReader::new(s.try_clone().unwrap());
                let mut line = String::new();
                r.read_line(&mut line).unwrap();
                let path = line.split(' ').nth(1).unwrap_or("/").to_string();
                let mut start = 0usize;
                loop {
                    let mut h = String::new();
                    if r.read_line(&mut h).unwrap() == 0 || h.trim().is_empty() {
                        break;
                    }
                    if let Some(v) = h.to_lowercase().strip_prefix("range: bytes=") {
                        start = v.trim().trim_end_matches('-').parse().unwrap_or(0);
                    }
                }
                let mut s = s;
                let data = files.lock().unwrap().get(&path).cloned();
                let Some(data) = data else {
                    let _ = s.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                    return;
                };
                let body = &data[start.min(data.len())..];
                let status = if start > 0 { "206 Partial Content" } else { "200 OK" };
                let _ = s.write_all(format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).as_bytes());
                let cut_now = cut.lock().unwrap().as_deref() == Some(path.as_str());
                if cut_now {
                    *cut.lock().unwrap() = None;
                    let _ = s.write_all(&body[..body.len() / 2]); // connexion coupée en plein milieu
                    let _ = s.shutdown(std::net::Shutdown::Both);
                    return;
                }
                let _ = s.write_all(body);
            });
        }
    });
    port
}

fn entry(port: u16, path: &str, data: &[u8]) -> FileEntry {
    FileEntry {
        path: path.into(),
        url: format!("http://127.0.0.1:{port}/{}", path.replace(' ', "%20")),
        size: data.len() as u64,
        sha256: sha(data),
        optional: false,
    }
}

#[test]
fn installe_met_a_jour_reprend_et_revient_en_arriere() {
    let game = std::env::temp_dir().join(format!("citizen-sync-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&game);
    let files: Arc<Mutex<HashMap<String, Vec<u8>>>> = Arc::default();
    let cut: Arc<Mutex<Option<String>>> = Arc::default();
    let port = serve(files.clone(), cut.clone());
    let p = Progress::new();

    let a = vec![1u8; 300_000];
    let b = vec![2u8; 120_000];
    let cfgf = b"option=1\n".to_vec();
    files.lock().unwrap().insert("/mods/a.jar".into(), a.clone());
    files.lock().unwrap().insert("/mods/b%20b.jar".into(), b.clone());
    files.lock().unwrap().insert("/config/x.toml".into(), cfgf.clone());
    // Le premier téléchargement de a.jar est coupé : la reprise doit finir le travail.
    *cut.lock().unwrap() = Some("/mods/a.jar".into());

    // Un mod perso du joueur : ne doit jamais être touché.
    std::fs::create_dir_all(game.join("mods")).unwrap();
    std::fs::write(game.join("mods/perso.jar"), b"a moi").unwrap();

    let m1 = Manifest {
        id: "thelastday".into(),
        version: "1.1".into(),
        minecraft: "1.21.1".into(),
        neoforge: "21.1.215".into(),
        managed_dirs: vec!["mods".into()],
        files: vec![entry(port, "mods/a.jar", &a), entry(port, "mods/b b.jar", &b), entry(port, "config/x.toml", &cfgf)],
        force: false,
        removed: vec![],
        offline: false,
    };
    let r1 = sync::sync(&game, &m1, &Options::default(), &p).expect("installation");
    assert_eq!(r1.added, 3);
    assert_eq!(std::fs::read(game.join("mods/a.jar")).unwrap(), a);
    assert!(sync::verify(&game, &m1).is_empty());
    assert_eq!(sync::untracked(&game, &m1), vec!["mods/perso.jar".to_string()]);

    // Version 1.2 : b retiré, a modifié.
    let a2 = vec![3u8; 50_000];
    files.lock().unwrap().insert("/mods/a.jar".into(), a2.clone());
    let mut m2 = m1.clone();
    m2.version = "1.2".into();
    m2.files = vec![entry(port, "mods/a.jar", &a2), entry(port, "config/x.toml", &cfgf)];
    let r2 = sync::sync(&game, &m2, &Options::default(), &p).expect("mise à jour");
    assert_eq!((r2.updated, r2.removed, r2.unchanged), (1, 1, 1));
    assert!(!game.join("mods/b b.jar").exists());
    assert_eq!(std::fs::read(game.join("mods/perso.jar")).unwrap(), b"a moi", "fichier perso intact");
    assert_eq!(sync::load_state(&game).version, "1.2");

    // Fichier abîmé : la vérification le voit, la réparation le remplace.
    std::fs::write(game.join("config/x.toml"), b"abime").unwrap();
    assert_eq!(sync::verify(&game, &m2), vec!["config/x.toml".to_string()]);
    sync::sync(&game, &m2, &Options::default(), &p).expect("réparation");
    assert!(sync::verify(&game, &m2).is_empty());

    // Retour à la version précédente (avant la réparation, puis avant 1.2).
    sync::rollback(&game).expect("retour 1");
    let v = sync::rollback(&game).expect("retour 2");
    assert_eq!(v, "1.1");
    assert_eq!(std::fs::read(game.join("mods/a.jar")).unwrap(), a);
    assert_eq!(std::fs::read(game.join("mods/b b.jar")).unwrap(), b);
    assert!(sync::load_state(&game).pinned);

    // Retiré depuis le panneau et ancienne version d'un mod : enlevés même sans venir du launcher.
    std::fs::write(game.join("mods/vieux.jar"), b"ancien").unwrap();
    std::fs::write(game.join("mods/a-0.9.jar"), b"ancienne version de a").unwrap();
    let mut m3 = m2.clone();
    m3.version = "1.3".into();
    m3.removed = vec!["mods/vieux.jar".into()];
    assert_eq!(sync::obsolete(&game, &m3).len(), 2);
    sync::sync(&game, &m3, &Options::default(), &p).expect("retraits du panneau");
    assert!(!game.join("mods/vieux.jar").exists() && !game.join("mods/a-0.9.jar").exists());
    assert!(game.join("mods/a.jar").exists());
    assert_eq!(std::fs::read(game.join("mods/perso.jar")).unwrap(), b"a moi", "mod perso jamais touché");

    // Nettoyage avec accord du joueur : le mod perso est mis de côté (pas supprimé).
    sync::sync(&game, &m2, &Options { clean_untracked: true, threads: 2 }, &p).expect("nettoyage");
    assert!(!game.join("mods/perso.jar").exists());
    assert!(!sync::backups(&game).is_empty());
    assert!(sync::journal(&game).contains("retiré"));
    let _ = std::fs::remove_dir_all(&game);
}
