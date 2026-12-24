//! Test complet (réseau) lancé sur GitHub Actions : `cargo test -- --ignored`.
//! Installe dans des dossiers temporaires comme le ferait un vrai joueur.
use citizen::{config, minecraft, targets, Progress};

#[test]
#[ignore]
fn installe_sur_tous_les_types_de_launchers() {
    let base = std::env::temp_dir().join("citizen-ci");
    let _ = std::fs::remove_dir_all(&base);
    let p = Progress::new();

    // 1. Launcher officiel (faux dossier .minecraft avec un fichier de profils)
    let mc = base.join(".minecraft");
    std::fs::create_dir_all(&mc).unwrap();
    std::fs::write(mc.join("launcher_profiles.json"), r#"{"profiles":{"vieux":{"name":"Mon profil","type":"custom"}},"version":3}"#).unwrap();
    targets::install_official(&mc, &p).expect("installation launcher officiel");
    assert!(minecraft::check_neoforge(&mc).unwrap().is_empty(), "NeoForge incomplet");
    let prof = std::fs::read_to_string(mc.join("launcher_profiles.json")).unwrap();
    assert!(prof.contains("\"citizen\"") && prof.contains("\"vieux\""), "profils mal écrits : {prof}");
    assert!(prof.contains(config::NEOFORGE_VERSION_ID));
    let mods = mc.join("mods");
    assert!(std::fs::read_dir(&mods).unwrap().flatten().any(|e| e.file_name().to_string_lossy().ends_with(".jar")));
    assert!(mc.join("servers.dat").is_file());

    // 2. Famille Prism / MultiMC
    let inst = base.join("instances");
    targets::install_mmc(&inst, "Prism Launcher", &p).expect("instance prism");
    assert!(inst.join("Citizen").join("mmc-pack.json").is_file());
    assert!(inst.join("Citizen").join("instance.cfg").is_file());

    // 3. Modpacks CurseForge et Modrinth
    let cf = targets::build_curseforge_zip(&base, &p).expect("zip curseforge");
    let mr = targets::build_mrpack(&base, &p).expect("mrpack");
    for f in [cf, mr] {
        let z = zip::ZipArchive::new(std::fs::File::open(&f).unwrap()).unwrap();
        let names: Vec<String> = z.file_names().map(String::from).collect();
        assert!(names.iter().any(|n| n.starts_with("overrides/mods/") && n.ends_with(".jar")), "{names:?}");
        assert!(names.iter().any(|n| n == "overrides/servers.dat"));
    }

    // 4. Détection : doit fonctionner sans planter sur une vraie machine Windows
    let found = targets::detect();
    assert!(!found.is_empty());
    for t in &found {
        println!("détecté : {} ({:?})", t.label, t.support);
    }
    for l in p.snapshot().log {
        println!("{l}");
    }
}

/// Citizen Updater doit toujours finir dans le dossier mods (GitHub, sinon copie intégrée).
#[test]
fn updater_toujours_installe() {
    let d = std::env::temp_dir().join("citizen-test-updater").join("mods");
    let _ = std::fs::remove_dir_all(&d);
    // une ancienne copie abîmée doit être remplacée
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("citizenupdater-1.0.0.jar"), b"abime").unwrap();
    let jar = citizen::updater::install_updater(&d, &citizen::Progress::new()).expect("updater");
    assert!(jar.is_file());
    let n = std::fs::read_dir(&d).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("citizenupdater")).count();
    assert_eq!(n, 1, "une seule copie attendue");
    assert!(zip::ZipArchive::new(std::fs::File::open(&jar).unwrap()).is_ok());
}

/// Moteur de jeu intégré + deux instances bien séparées (lancé sur GitHub Actions).
#[test]
#[ignore]
fn prism_et_deux_instances_separees() {
    let p = citizen::Progress::new();
    let exe = citizen::prism::ensure(&p).expect("Prism Launcher portable");
    assert!(exe.is_file());
    let java = citizen::java::ensure_java(&p, true).expect("java");
    let (cfg, _) = citizen::remote::load();
    let mut dirs = vec![];
    for srv in &cfg.servers {
        let m = citizen::sync::Manifest {
            id: srv.id.clone(),
            version: "test".into(),
            minecraft: "1.21.1".into(),
            neoforge: "21.1.215".into(),
            managed_dirs: vec!["mods".into()],
            files: vec![],
            force: false,
            removed: vec![],
            offline: false,
        };
        let game = citizen::instance::write_instance(srv, &m, &Default::default(), &java).expect("instance");
        let inst = game.parent().unwrap();
        assert!(inst.join("instance.cfg").is_file() && inst.join("mmc-pack.json").is_file());
        for d in ["mods", "config", "resourcepacks", "saves", "logs"] {
            assert!(game.join(d).is_dir(), "{d} manquant pour {}", srv.id);
        }
        println!("{} -> {}", srv.name, game.display());
        dirs.push(game);
    }
    assert_eq!(dirs.len(), 2);
    assert_ne!(dirs[0], dirs[1], "les deux serveurs doivent avoir des dossiers différents");
}
