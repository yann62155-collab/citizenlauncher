//! Recherche de tous les launchers Minecraft du PC et installation de Citizen dans celui choisi.

use crate::{config, java, minecraft, servers, updater, Progress};
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Official,
    /// Prism Launcher, PolyMC, PollyMC, MultiMC, UltimMC (même format d'instance).
    MultiMcFamily,
    CurseForge,
    Modrinth,
    GdLauncher,
    AtLauncher,
    /// Fichier modpack pour un launcher non détecté.
    OtherPack,
    /// Launcher incompatible avec NeoForge (AZ, Lunar, Badlion, Feather).
    Incompatible,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Support {
    /// Tout est fait automatiquement.
    Auto,
    /// Fichier modpack créé et ouvert : le joueur confirme l'import.
    Import,
    /// Impossible (le launcher ne charge pas NeoForge).
    None,
}

#[derive(Clone, Debug)]
pub struct Target {
    pub kind: Kind,
    pub label: String,
    /// Dossier de données du launcher (ou dossier des instances pour la famille MultiMC).
    pub path: PathBuf,
    /// Programme du launcher, pour l'ouvrir après l'installation.
    pub exe: Option<PathBuf>,
    pub support: Support,
    pub note: String,
    /// Dernière utilisation estimée (date de modification de ses fichiers).
    pub last_used: Option<SystemTime>,
    /// Citizen semble déjà installé dans ce launcher.
    pub installed: bool,
}

impl Target {
    pub fn last_used_text(&self) -> Option<String> {
        let t = self.last_used?;
        let days = SystemTime::now().duration_since(t).ok()?.as_secs() / 86400;
        Some(match days {
            0 => "utilisé aujourd'hui".into(),
            1 => "utilisé hier".into(),
            d if d < 60 => format!("utilisé il y a {d} jours"),
            d => format!("utilisé il y a {} mois", d / 30),
        })
    }
}

fn home() -> PathBuf {
    dirs::home_dir().unwrap_or_else(|| PathBuf::from("."))
}
fn local() -> PathBuf {
    dirs::data_local_dir().unwrap_or_else(config::appdata)
}
fn env_dir(var: &str) -> Option<PathBuf> {
    std::env::var_os(var).map(PathBuf::from)
}

fn mtime(p: &Path) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}
fn newest(paths: &[PathBuf]) -> Option<SystemTime> {
    paths.iter().filter_map(|p| mtime(p)).max()
}
fn first_file(c: &[PathBuf]) -> Option<PathBuf> {
    c.iter().find(|p| p.is_file()).cloned()
}

/// Dossier des instances d'un launcher de la famille MultiMC (lit InstanceDir dans le .cfg).
fn mmc_instances(dir: &Path, cfg_name: &str) -> PathBuf {
    let cfg = std::fs::read_to_string(dir.join(cfg_name)).unwrap_or_default();
    for line in cfg.lines() {
        if let Some(v) = line.strip_prefix("InstanceDir=") {
            let v = v.trim().trim_matches('"');
            if !v.is_empty() {
                let p = PathBuf::from(v);
                return if p.is_absolute() { p } else { dir.join(p) };
            }
        }
    }
    dir.join("instances")
}

/// Cherche tous les launchers Minecraft connus. Les compatibles d'abord, du plus récemment utilisé au plus ancien.
pub fn detect() -> Vec<Target> {
    let ad = config::appdata();
    let mut t: Vec<Target> = vec![];

    // Launcher officiel (version classique ou application Xbox / Microsoft Store)
    let mc = ad.join(".minecraft");
    let profiles = [mc.join("launcher_profiles.json"), mc.join("launcher_profiles_microsoft_store.json")];
    if profiles.iter().any(|p| p.is_file()) || mc.join("versions").is_dir() {
        let pf = env_dir("ProgramFiles(x86)").unwrap_or_else(|| PathBuf::from("C:\\Program Files (x86)"));
        let pf64 = env_dir("ProgramFiles").unwrap_or_else(|| PathBuf::from("C:\\Program Files"));
        let exe = first_file(&[
            pf.join("Minecraft Launcher").join("MinecraftLauncher.exe"),
            pf64.join("Minecraft Launcher").join("MinecraftLauncher.exe"),
            local().join("Programs").join("Minecraft Launcher").join("MinecraftLauncher.exe"),
        ]);
        let installed = profiles.iter().any(|p| std::fs::read_to_string(p).map(|s| s.contains("\"citizen\"")).unwrap_or(false));
        t.push(Target {
            kind: Kind::Official,
            label: "Launcher officiel Minecraft".into(),
            last_used: newest(&[profiles[0].clone(), profiles[1].clone(), mc.join("logs").join("latest.log")]),
            path: mc,
            exe,
            support: Support::Auto,
            note: "Installe NeoForge, Citizen Updater dans .minecraft\\mods et un profil « Citizen ».".into(),
            installed,
        });
    }

    // Famille MultiMC : données dans %APPDATA% (installés) ou dossiers portables.
    let mut mmc: Vec<(String, PathBuf, &str, Vec<PathBuf>)> = vec![
        ("Prism Launcher".into(), ad.join("PrismLauncher"), "prismlauncher.cfg",
            vec![local().join("Programs").join("PrismLauncher").join("prismlauncher.exe"), ad.join("PrismLauncher").join("prismlauncher.exe")]),
        ("PolyMC".into(), ad.join("PolyMC"), "polymc.cfg",
            vec![local().join("Programs").join("PolyMC").join("polymc.exe"), ad.join("PolyMC").join("polymc.exe")]),
        ("PollyMC".into(), ad.join("PollyMC"), "pollymc.cfg",
            vec![local().join("Programs").join("PollyMC").join("pollymc.exe"), ad.join("PollyMC").join("pollymc.exe")]),
    ];
    // MultiMC / UltimMC / Prism portable : on regarde les emplacements habituels.
    let portable_roots = [
        home(),
        home().join("Desktop"),
        home().join("Bureau"),
        home().join("Downloads"),
        home().join("Documents"),
        local().join("Programs"),
        PathBuf::from("C:\\"),
        PathBuf::from("C:\\Games"),
        PathBuf::from("D:\\"),
        PathBuf::from("D:\\Games"),
    ];
    for root in portable_roots {
        for (name, cfg, exe) in [
            ("MultiMC", "multimc.cfg", "MultiMC.exe"),
            ("UltimMC", "ultimmc.cfg", "UltimMC.exe"),
            ("PrismLauncher", "prismlauncher.cfg", "prismlauncher.exe"),
        ] {
            let d = root.join(name);
            if d.join(exe).is_file() && d.join(cfg).is_file() {
                mmc.push((format!("{name} (portable)"), d.clone(), cfg, vec![d.join(exe)]));
            }
        }
    }
    for (label, dir, cfg, exes) in mmc {
        if !dir.join(cfg).is_file() && !dir.join("instances").is_dir() {
            continue;
        }
        if t.iter().any(|x| x.kind == Kind::MultiMcFamily && x.path == mmc_instances(&dir, cfg)) {
            continue;
        }
        let inst = mmc_instances(&dir, cfg);
        t.push(Target {
            kind: Kind::MultiMcFamily,
            label,
            installed: inst.join("Citizen").join("mmc-pack.json").is_file(),
            last_used: newest(&[dir.join(cfg), dir.join("logs"), inst.clone()]),
            path: inst,
            exe: first_file(&exes),
            support: Support::Auto,
            note: "Crée une instance « Citizen » qui rejoint directement le serveur.".into(),
        });
    }

    // CurseForge
    let cf_exe = first_file(&[local().join("Programs").join("CurseForge Windows").join("CurseForge.exe")]);
    let cf = home().join("curseforge").join("minecraft");
    if cf.is_dir() || cf_exe.is_some() {
        t.push(Target {
            kind: Kind::CurseForge,
            label: "CurseForge".into(),
            last_used: newest(&[cf.join("Instances"), cf.clone()]),
            installed: cf.join("Instances").join("Citizen").is_dir(),
            path: cf,
            exe: cf_exe,
            support: Support::Import,
            note: "Crée Citizen.zip sur ton Bureau et ouvre CurseForge : Créer un profil → Importer → Citizen.zip.".into(),
        });
    }

    // Modrinth App
    for name in ["ModrinthApp", "com.modrinth.theseus"] {
        let d = ad.join(name);
        if d.is_dir() {
            t.push(Target {
                kind: Kind::Modrinth,
                label: "Modrinth App".into(),
                last_used: newest(&[d.join("app.db"), d.join("profiles"), d.clone()]),
                installed: d.join("profiles").join("Citizen").is_dir(),
                exe: first_file(&[
                    local().join("Modrinth App").join("Modrinth App.exe"),
                    local().join("Programs").join("Modrinth App").join("Modrinth App.exe"),
                ]),
                path: d,
                support: Support::Import,
                note: "Crée Citizen.mrpack et l'ouvre dans Modrinth App : il reste à cliquer sur Installer.".into(),
            });
            break;
        }
    }

    // GDLauncher
    for name in ["gdlauncher_carbon", "gdlauncher_next"] {
        let d = ad.join(name);
        if d.is_dir() {
            t.push(Target {
                kind: Kind::GdLauncher,
                label: "GDLauncher".into(),
                last_used: mtime(&d),
                installed: false,
                exe: first_file(&[local().join("Programs").join("gdlauncher-carbon").join("GDLauncher.exe")]),
                path: d,
                support: Support::Import,
                note: "Crée Citizen.zip sur ton Bureau : dans GDLauncher, Ajouter une instance → Importer.".into(),
            });
            break;
        }
    }

    // ATLauncher
    let atl = ad.join("ATLauncher");
    if atl.is_dir() {
        t.push(Target {
            kind: Kind::AtLauncher,
            label: "ATLauncher".into(),
            last_used: newest(&[atl.join("configs"), atl.join("instances")]),
            installed: atl.join("instances").join("Citizen").is_dir(),
            exe: first_file(&[atl.join("ATLauncher.exe")]),
            path: atl,
            support: Support::Import,
            note: "Crée Citizen.zip sur ton Bureau : dans ATLauncher, Instances → Importer.".into(),
        });
    }

    // Launchers qui ne chargent pas NeoForge
    let incompatibles: [(&str, Vec<PathBuf>); 4] = [
        ("AZ Launcher", vec![ad.join(".azclient"), ad.join(".azlauncher"), ad.join("AZ Launcher"), local().join("Programs").join("AZ Launcher")]),
        ("Lunar Client", vec![home().join(".lunarclient")]),
        ("Badlion Client", vec![ad.join("Badlion Client"), local().join("Programs").join("Badlion Client")]),
        ("Feather Client", vec![ad.join(".feather"), local().join("Programs").join("feather-launcher")]),
    ];
    for (name, paths) in incompatibles {
        if let Some(p) = paths.iter().find(|p| p.exists()) {
            t.push(Target {
                kind: Kind::Incompatible,
                label: name.into(),
                path: p.clone(),
                exe: None,
                support: Support::None,
                note: format!("{name} ne charge pas les mods NeoForge de Citizen. Choisis un autre launcher de la liste."),
                last_used: None,
                installed: false,
            });
        }
    }

    // Toujours possible : un fichier modpack universel.
    t.push(Target {
        kind: Kind::OtherPack,
        label: "Autre launcher (fichier modpack)".into(),
        path: PathBuf::new(),
        exe: None,
        support: Support::Import,
        note: "Crée Citizen.zip sur ton Bureau, à importer dans tout launcher compatible CurseForge.".into(),
        last_used: None,
        installed: false,
    });

    // Tri : automatique > import > incompatible ; puis le plus récemment utilisé.
    let rank = |x: &Target| match (x.kind, x.support) {
        (Kind::OtherPack, _) => 3,
        (_, Support::Auto) => 0,
        (_, Support::Import) => 1,
        (_, Support::None) => 4,
    };
    t.sort_by(|a, b| rank(a).cmp(&rank(b)).then(b.last_used.cmp(&a.last_used)));
    t
}

/// Index proposé par défaut : le launcher compatible le plus récemment utilisé.
pub fn default_choice(t: &[Target]) -> usize {
    t.iter()
        .enumerate()
        .filter(|(_, x)| x.support != Support::None && x.kind != Kind::OtherPack)
        .max_by_key(|(_, x)| (x.last_used, x.support == Support::Auto))
        .map(|(i, _)| i)
        .unwrap_or(0)
}

/// Le launcher est-il ouvert ? (Windows) — le launcher officiel réécrit ses profils en se fermant.
pub fn is_running(target: &Target) -> bool {
    #[cfg(windows)]
    {
        let names: &[&str] = match target.kind {
            Kind::Official => &["MinecraftLauncher.exe", "Minecraft.exe"],
            _ => &[],
        };
        for n in names {
            let mut c = std::process::Command::new("tasklist");
            c.args(["/FI", &format!("IMAGENAME eq {n}"), "/NH"]);
            minecraft::hide_window(&mut c);
            if let Ok(o) = c.output() {
                if String::from_utf8_lossy(&o.stdout).to_lowercase().contains(&n.to_lowercase()) {
                    return true;
                }
            }
        }
        false
    }
    #[cfg(not(windows))]
    {
        let _ = target;
        false
    }
}

/// Résultat d'une installation.
pub struct Done {
    pub message: String,
    /// Fichier créé (modpack) à ouvrir ou montrer.
    pub file: Option<PathBuf>,
    /// Dossier des mods où Citizen Updater a été mis.
    pub mods_dir: Option<PathBuf>,
}

/// Installe Citizen pour la cible choisie.
pub fn install(target: &Target, progress: &Progress) -> Result<Done> {
    match target.kind {
        Kind::Official => install_official(&target.path, progress),
        Kind::MultiMcFamily => install_mmc(&target.path, &target.label, progress),
        Kind::CurseForge | Kind::GdLauncher | Kind::AtLauncher | Kind::OtherPack => {
            let p = build_curseforge_zip(&desktop(), progress)?;
            if let Some(exe) = &target.exe {
                let _ = std::process::Command::new(exe).spawn();
            }
            Ok(Done { message: format!("Citizen.zip est prêt sur ton Bureau. {}", target.note), file: Some(p), mods_dir: None })
        }
        Kind::Modrinth => {
            let p = build_mrpack(&desktop(), progress)?;
            let _ = open::that(&p);
            Ok(Done {
                message: "Citizen.mrpack est prêt et s'ouvre dans Modrinth App : clique sur « Installer ».".into(),
                file: Some(p),
                mods_dir: None,
            })
        }
        Kind::Incompatible => bail!("{}", target.note),
    }
}

/// Ouvre le launcher (et lance directement Citizen pour la famille MultiMC).
pub fn open_launcher(target: &Target, file: Option<&Path>) {
    match (target.kind, &target.exe) {
        (Kind::MultiMcFamily, Some(exe)) => {
            let _ = std::process::Command::new(exe).args(["--launch", "Citizen"]).spawn();
        }
        (_, Some(exe)) => {
            let _ = std::process::Command::new(exe).spawn();
        }
        (Kind::Official, None) => {
            // Version Xbox / Microsoft Store.
            let _ = std::process::Command::new("explorer.exe")
                .arg("shell:AppsFolder\\Microsoft.4297127D64EC6_8wekyb3d8bbwe!Minecraft")
                .spawn();
        }
        _ => {
            if let Some(f) = file {
                let _ = open::that(f.parent().unwrap_or(f));
            }
        }
    }
}

pub fn now_iso() -> String {
    let secs = SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400);
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.000Z", rem / 3600, rem / 60 % 60, rem % 60)
}

/// Launcher officiel : NeoForge, Citizen Updater et serveur dans le .minecraft du launcher + profil « Citizen ».
pub fn install_official(mc: &Path, progress: &Progress) -> Result<Done> {
    // NeoForge : seulement s'il n'est pas déjà installé complètement.
    let already = minecraft::check_neoforge(mc).map(|m| m.is_empty()).unwrap_or(false);
    if !already {
        let java = java::ensure_java(progress, false)?;
        minecraft::run_neoforge_installer(mc, &java, progress)?;
    }
    let missing = minecraft::check_neoforge(mc)?;
    if !missing.is_empty() {
        bail!("installation NeoForge incomplète ({} fichiers manquants)", missing.len());
    }
    // Tout va dans le .minecraft du launcher (mods, liste des serveurs).
    let game = mc.to_path_buf();
    let mods = game.join("mods");
    updater::install_updater(&mods, progress)?;
    servers::add_citizen(&game)?;

    progress.step("Ajout du profil Citizen…");
    let mut written = false;
    for file in ["launcher_profiles.json", "launcher_profiles_microsoft_store.json"] {
        let p = mc.join(file);
        if !p.is_file() {
            continue;
        }
        let mut v: Value = serde_json::from_str(&std::fs::read_to_string(&p)?).unwrap_or_else(|_| json!({}));
        if !v["profiles"].is_object() {
            v["profiles"] = json!({});
        }
        let now = now_iso();
        v["profiles"]["citizen"] = json!({
            "name": "Citizen",
            "type": "custom",
            "icon": "Crafting_Table",
            "lastVersionId": config::NEOFORGE_VERSION_ID,
            "javaArgs": format!("-Xmx{}M -Xms2048M -XX:+UseG1GC", config::RAM_DEFAULT_MB),
            "created": now,
            "lastUsed": now,
        });
        std::fs::write(&p, serde_json::to_string_pretty(&v)?)?;
        written = true;
    }
    if !written {
        bail!("fichier de profils du launcher officiel introuvable : ouvre le launcher officiel une fois, puis recommence");
    }
    Ok(Done {
        message: "Profil « Citizen » ajouté. Dans le launcher officiel, choisis-le à gauche du bouton Jouer : le serveur est déjà dans ta liste multijoueur.".into(),
        file: None,
        mods_dir: Some(mods),
    })
}

/// Prism / PolyMC / PollyMC / MultiMC / UltimMC : instance « Citizen ».
pub fn install_mmc(instances: &Path, label: &str, progress: &Progress) -> Result<Done> {
    progress.step("Création de l'instance Citizen…");
    let inst = instances.join("Citizen");
    let game = inst.join(".minecraft");
    let old_game = inst.join("minecraft");
    let game = if old_game.is_dir() { old_game } else { game };
    std::fs::create_dir_all(&game)?;
    std::fs::write(
        inst.join("instance.cfg"),
        format!(
            "[General]\nConfigVersion=1.2\nInstanceType=OneSix\nname=Citizen\niconKey=default\n\
             OverrideMemory=true\nMaxMemAlloc={}\nMinMemAlloc=2048\n\
             JoinServerOnLaunch=true\nJoinServerOnLaunchAddress={}\n",
            config::RAM_DEFAULT_MB,
            config::SERVER_ADDRESS
        ),
    )?;
    std::fs::write(
        inst.join("mmc-pack.json"),
        serde_json::to_string_pretty(&json!({
            "components": [
                { "uid": "net.minecraft", "version": config::MC_VERSION, "important": true },
                { "uid": "net.neoforged", "version": config::NEOFORGE_VERSION }
            ],
            "formatVersion": 1
        }))?,
    )?;
    let mods = game.join("mods");
    updater::install_updater(&mods, progress)?;
    servers::add_citizen(&game)?;
    Ok(Done {
        mods_dir: Some(mods),
        message: format!("Instance « Citizen » créée dans {label}. Lance-la : NeoForge se télécharge au premier démarrage, puis tu arrives sur le serveur."),
        file: None,
    })
}

pub fn desktop() -> PathBuf {
    dirs::desktop_dir().unwrap_or_else(home)
}

fn updater_bytes(progress: &Progress) -> Result<(String, Vec<u8>)> {
    let tmp = config::root_dir().join("cache").join("pack-mods");
    let _ = std::fs::remove_dir_all(&tmp);
    let jar = updater::install_updater(&tmp, progress)?;
    let name = jar.file_name().unwrap().to_string_lossy().to_string();
    Ok((name, std::fs::read(&jar)?))
}

fn write_pack(dest: &Path, index_name: &str, index: &Value, progress: &Progress) -> Result<PathBuf> {
    let (jar_name, jar) = updater_bytes(progress)?;
    progress.step("Création du fichier modpack…");
    std::fs::create_dir_all(dest.parent().unwrap_or(Path::new(".")))?;
    let f = std::fs::File::create(dest).with_context(|| format!("création de {}", dest.display()))?;
    let mut z = zip::ZipWriter::new(f);
    let opt = zip::write::SimpleFileOptions::default();
    z.start_file(index_name, opt)?;
    z.write_all(serde_json::to_string_pretty(index)?.as_bytes())?;
    z.start_file(format!("overrides/mods/{jar_name}"), opt)?;
    z.write_all(&jar)?;
    z.start_file("overrides/servers.dat", opt)?;
    z.write_all(&servers::encode(&[servers::Entry { name: config::SERVER_NAME.into(), ip: config::SERVER_ADDRESS.into() }]))?;
    z.finish()?;
    Ok(dest.to_path_buf())
}

/// Modpack au format CurseForge (aussi accepté par GDLauncher, ATLauncher, Prism…).
pub fn build_curseforge_zip(dir: &Path, progress: &Progress) -> Result<PathBuf> {
    let manifest = json!({
        "minecraft": {
            "version": config::MC_VERSION,
            "modLoaders": [{ "id": config::NEOFORGE_VERSION_ID, "primary": true }],
            "recommendedRam": config::RAM_DEFAULT_MB
        },
        "manifestType": "minecraftModpack",
        "manifestVersion": 1,
        "name": "Citizen",
        "version": env!("CARGO_PKG_VERSION"),
        "author": "Citizen",
        "files": [],
        "overrides": "overrides"
    });
    write_pack(&dir.join("Citizen.zip"), "manifest.json", &manifest, progress)
}

/// Modpack au format Modrinth (.mrpack).
pub fn build_mrpack(dir: &Path, progress: &Progress) -> Result<PathBuf> {
    let index = json!({
        "formatVersion": 1,
        "game": "minecraft",
        "versionId": env!("CARGO_PKG_VERSION"),
        "name": "Citizen",
        "summary": "Serveur RP Citizen",
        "files": [],
        "dependencies": { "minecraft": config::MC_VERSION, "neoforge": config::NEOFORGE_VERSION }
    });
    write_pack(&dir.join("Citizen.mrpack"), "modrinth.index.json", &index, progress)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn iso() {
        let s = now_iso();
        assert_eq!(s.len(), 24);
    }
    #[test]
    fn mmc_cfg() {
        let d = std::env::temp_dir().join("citizen-test-mmc");
        let _ = std::fs::create_dir_all(&d);
        std::fs::write(d.join("prismlauncher.cfg"), "InstanceDir=ailleurs\n").unwrap();
        assert_eq!(mmc_instances(&d, "prismlauncher.cfg"), d.join("ailleurs"));
        std::fs::write(d.join("prismlauncher.cfg"), "Autre=1\n").unwrap();
        assert_eq!(mmc_instances(&d, "prismlauncher.cfg"), d.join("instances"));
    }
}
