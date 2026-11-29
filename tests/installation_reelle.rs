//! Test complet (réseau) lancé sur GitHub Actions : `cargo test -- --ignored`.
use citizen::{java, minecraft, servers, updater, config, targets, Progress};

#[test]
#[ignore]
fn installe_java_minecraft_neoforge_updater() {
    let p = Progress::new();
    let jc = java::ensure_java(&p, false).expect("java");
    let _jg = java::ensure_java(&p, true).expect("javaw");
    minecraft::prepare(&p, &jc).expect("minecraft + neoforge");
    let missing = minecraft::missing_files().expect("lecture versions");
    assert!(missing.is_empty(), "fichiers manquants : {missing:?}");
    let jar = updater::install_updater(&config::game_dir().join("mods"), &p).expect("updater");
    assert!(jar.is_file());
    servers::add_citizen(&config::game_dir()).unwrap();
    let pack = targets::build_curseforge_zip(&p).expect("zip curseforge");
    assert!(pack.is_file());
    let mr = targets::build_mrpack(&p).expect("mrpack");
    assert!(mr.is_file());
    for l in p.snapshot().log { println!("{l}"); }
}
