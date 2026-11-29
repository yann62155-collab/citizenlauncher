//! Détection des launchers installés et installation de Citizen dans chacun.

use crate::{config, java, minecraft, net, servers, updater, Progress};
use anyhow::{Context, Result};
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    CitizenLauncher,
    Official,
    Prism,
    CurseForge,
    Modrinth,
    GdLauncher,
    AtLauncher,
    Az,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Support {
    /// Tout est fait automatiquement.
    Auto,
    /// On crée un fichier modpack que le joueur importe en 1 clic.
    Import,
    /// Launcher incompatible avec les mods NeoForge.
    None,
}

#[derive(Clone, Debug)]
pub struct Target {
    pub kind: Kind,
    pub label: String,
    pub path: PathBuf,
    pub support: Support,
    pub note: String,
    /// Faux pour l'entrée générique « Autre launcher » (pas détectée sur le PC).
    pub detected: bool,
}

fn home() -> PathBuf {
    dirs::home_dir().unwrap_or_else(|| PathBuf::from("."))
}
fn local() -> PathBuf {
    dirs::data_local_dir().unwrap_or_else(config::appdata)
}

/// Dossier des instances Prism / PolyMC / PollyMC (lit InstanceDir dans le .cfg).
fn mmc_instances(dir: &Path, cfg_name: &str) -> PathBuf {
    let cfg = std::fs::read_to_string(dir.join(cfg_name)).unwrap_or_default();
    for line in cfg.lines() {
        if let Some(v) = line.strip_prefix("InstanceDir=") {
            let p = PathBuf::from(v.trim());
            return if p.is_absolute() { p } else { dir.join(p) };
        }
    }
    dir.join("instances")
}

pub fn detect() -> Vec<Target> {
    let ad = config::appdata();
    let mut t = vec![Target {
        kind: Kind::CitizenLauncher,
        label: "Launcher Citizen (recommandé)".into(),
        path: local().join("Programs").join("Citizen"),
        support: Support::Auto,
        note: "Connexion Microsoft, mises à jour et serveur intégrés. Rien à régler.".into(),
        detected: true,
    }];

    let mc = ad.join(".minecraft");
    if mc.join("launcher_profiles.json").is_file()
        || mc.join("launcher_profiles_microsoft_store.json").is_file()
        || mc.is_dir()
    {
        t.push(Target {
            kind: Kind::Official,
            label: "Launcher officiel Minecraft".into(),
            path: mc,
            support: Support::Auto,
            note: "Ajoute un profil « Citizen ». Ferme le launcher officiel avant d'installer.".into(),
            detected: true,
        });
    }
    for (name, cfg) in [("PrismLauncher", "prismlauncher.cfg"), ("PolyMC", "polymc.cfg"), ("PollyMC", "pollymc.cfg")] {
        let d = ad.join(name);
        if d.is_dir() {
            t.push(Target {
                kind: Kind::Prism,
                label: format!("{name}"),
                path: mmc_instances(&d, cfg),
                support: Support::Auto,
                note: "Crée une instance « Citizen » prête à jouer.".into(),
                detected: true,
            });
        }
    }
    let cf = home().join("curseforge").join("minecraft");
    if cf.is_dir() || local().join("Programs").join("CurseForge Windows").is_dir() {
        t.push(Target {
            kind: Kind::CurseForge,
            label: "CurseForge".into(),
            path: cf,
            support: Support::Import,
            note: "Crée Citizen.zip sur ton Bureau : dans CurseForge, Créer un profil > Importer.".into(),
            detected: true,
        });
    }
    for name in ["ModrinthApp", "com.modrinth.theseus"] {
        let d = ad.join(name);
        if d.is_dir() {
            t.push(Target {
                kind: Kind::Modrinth,
                label: "Modrinth App".into(),
                path: d,
                support: Support::Import,
                note: "Crée Citizen.mrpack sur ton Bureau et l'ouvre dans Modrinth App.".into(),
                detected: true,
            });
            break;
        }
    }
    for name in ["gdlauncher_carbon", "gdlauncher_next"] {
        let d = ad.join(name);
        if d.is_dir() {
            t.push(Target {
                kind: Kind::GdLauncher,
                label: "GDLauncher".into(),
                path: d,
                support: Support::Import,
                note: "Crée Citizen.zip sur ton Bureau : dans GDLauncher, Ajouter une instance > Importer.".into(),
                detected: true,
            });
            break;
        }
    }
    let atl = ad.join("ATLauncher");
    if atl.is_dir() {
        t.push(Target {
            kind: Kind::AtLauncher,
            label: "ATLauncher".into(),
            path: atl,
            support: Support::Import,
            note: "Crée Citizen.zip sur ton Bureau : dans ATLauncher, Instances > Importer.".into(),
            detected: true,
        });
    }
    let az_candidates = [
        ad.join(".azclient"),
        ad.join(".azlauncher"),
        ad.join("AZ Launcher"),
        local().join("Programs").join("AZ Launcher"),
        local().join("Programs").join("az-launcher"),
    ];
    if let Some(p) = az_candidates.iter().find(|p| p.exists()) {
        t.push(Target {
            kind: Kind::Az,
            label: "AZ Launcher".into(),
            path: p.clone(),
            support: Support::None,
            note: "AZ Launcher ne charge pas les mods NeoForge de Citizen. Choisis le Launcher Citizen.".into(),
            detected: true,
        });
    }
    t.push(Target {
        kind: Kind::CurseForge,
        label: "Autre launcher (fichier modpack)".into(),
        path: PathBuf::new(),
        support: Support::Import,
        note: "Crée Citizen.zip sur ton Bureau, à importer dans n'importe quel launcher compatible CurseForge.".into(),
        detected: false,
    });
    t
}

/// Index proposé par défaut : le launcher du joueur s'il en a un, sinon le premier.
pub fn default_choice(t: &[Target]) -> usize {
    t.iter()
        .position(|x| x.detected && x.kind != Kind::CitizenLauncher && x.support != Support::None)
        .unwrap_or(0)
}

/// Installe Citizen pour la cible choisie. Renvoie un message final pour le joueur.
pub fn install(target: &Target, progress: &Progress) -> Result<String> {
    match target.kind {
        Kind::CitizenLauncher => install_citizen_launcher(target, progress),
        Kind::Official => install_official(&target.path, progress),
        Kind::Prism => install_prism(&target.path, progress),
        Kind::CurseForge | Kind::GdLauncher | Kind::AtLauncher => {
            let p = build_curseforge_zip(progress)?;
            let _ = open::that(p.parent().unwrap_or(&p));
            Ok(format!("{} est prêt. {}", p.display(), target.note))
        }
        Kind::Modrinth => {
            let p = build_mrpack(progress)?;
            let _ = open::that(&p);
            Ok(format!("{} est prêt et va s'ouvrir dans Modrinth App. Clique sur « Installer ».", p.display()))
        }
        Kind::Az => anyhow::bail!("{}", target.note),
    }
}

fn now_iso() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400);
    // Conversion jours -> date (algorithme de Howard Hinnant).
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

fn install_official(mc: &Path, progress: &Progress) -> Result<String> {
    let java = java::ensure_java(progress, false)?;
    minecraft::run_neoforge_installer(mc, &java, progress)?;
    let game = config::root_dir().join("officiel");
    updater::install_updater(&game.join("mods"), progress)?;
    servers::add_citizen(&game)?;

    progress.step("Ajout du profil Citizen…");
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
            "gameDir": game.to_string_lossy(),
            "javaArgs": format!("-Xmx{}M -Xms2048M -XX:+UseG1GC", config::RAM_DEFAULT_MB),
            "created": now,
            "lastUsed": now,
        });
        std::fs::write(&p, serde_json::to_string_pretty(&v)?)?;
    }
    Ok("Citizen est installé. Ouvre le launcher officiel, choisis le profil « Citizen » puis Jouer : le serveur est déjà dans ta liste multijoueur.".into())
}

fn install_prism(instances: &Path, progress: &Progress) -> Result<String> {
    progress.step("Création de l'instance Citizen…");
    let inst = instances.join("Citizen");
    let game = inst.join("minecraft");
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
    updater::install_updater(&game.join("mods"), progress)?;
    servers::add_citizen(&game)?;
    Ok("L'instance « Citizen » est créée. Redémarre ton launcher, puis lance Citizen : il rejoint directement le serveur.".into())
}

fn desktop() -> PathBuf {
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
    let f = std::fs::File::create(dest).with_context(|| format!("création de {}", dest.display()))?;
    let mut z = zip::ZipWriter::new(f);
    let opt = zip::write::SimpleFileOptions::default();
    z.start_file(index_name, opt)?;
    z.write_all(serde_json::to_string_pretty(index)?.as_bytes())?;
    z.start_file(format!("overrides/mods/{jar_name}"), opt)?;
    z.write_all(&jar)?;
    z.start_file("overrides/servers.dat", opt)?;
    z.write_all(&servers::encode(&[servers::Entry {
        name: config::SERVER_NAME.into(),
        ip: config::SERVER_ADDRESS.into(),
    }]))?;
    z.finish()?;
    Ok(dest.to_path_buf())
}

/// Modpack au format CurseForge (aussi accepté par GDLauncher, ATLauncher, Prism…).
pub fn build_curseforge_zip(progress: &Progress) -> Result<PathBuf> {
    let manifest = json!({
        "minecraft": {
            "version": config::MC_VERSION,
            "modLoaders": [{ "id": config::NEOFORGE_VERSION_ID, "primary": true }]
        },
        "manifestType": "minecraftModpack",
        "manifestVersion": 1,
        "name": "Citizen",
        "version": env!("CARGO_PKG_VERSION"),
        "author": "Citizen",
        "files": [],
        "overrides": "overrides"
    });
    write_pack(&desktop().join("Citizen.zip"), "manifest.json", &manifest, progress)
}

/// Modpack au format Modrinth (.mrpack).
pub fn build_mrpack(progress: &Progress) -> Result<PathBuf> {
    let index = json!({
        "formatVersion": 1,
        "game": "minecraft",
        "versionId": env!("CARGO_PKG_VERSION"),
        "name": "Citizen",
        "summary": "Serveur RP Citizen",
        "files": [],
        "dependencies": { "minecraft": config::MC_VERSION, "neoforge": config::NEOFORGE_VERSION }
    });
    write_pack(&desktop().join("Citizen.mrpack"), "modrinth.index.json", &index, progress)
}

fn install_citizen_launcher(target: &Target, progress: &Progress) -> Result<String> {
    progress.step("Téléchargement du Launcher Citizen…");
    let dir = &target.path;
    std::fs::create_dir_all(dir)?;
    let exe = dir.join(if cfg!(windows) { "CitizenLauncher.exe" } else { "CitizenLauncher" });
    // Si le launcher est à côté de l'installateur (même archive), on le copie ; sinon GitHub.
    let beside = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join(exe.file_name().unwrap())))
        .filter(|p| p.is_file());
    match beside {
        Some(src) => {
            std::fs::copy(src, &exe)?;
        }
        None => {
            let suffix = if cfg!(windows) { "launcher.exe" } else { "launcher" };
            let a = updater::latest_asset(config::LAUNCHER_REPO, suffix)?;
            let tmp = exe.with_extension("new");
            net::download(&net::client(), &a.url, &tmp, None)?;
            let _ = std::fs::remove_file(&exe);
            std::fs::rename(&tmp, &exe)?;
        }
    }
    shortcut(&exe)?;
    let _ = std::process::Command::new(&exe).spawn();
    Ok("Le Launcher Citizen est installé (raccourci sur le Bureau) et va s'ouvrir.".into())
}

#[cfg(windows)]
fn shortcut(exe: &Path) -> Result<()> {
    let ps = |lnk: PathBuf| {
        format!(
            "$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{}');$s.TargetPath='{}';$s.WorkingDirectory='{}';$s.Save()",
            lnk.display().to_string().replace('\'', "''"),
            exe.display().to_string().replace('\'', "''"),
            exe.parent().unwrap().display().to_string().replace('\'', "''")
        )
    };
    let mut links = vec![desktop().join("Citizen.lnk")];
    if let Some(start) = dirs::data_dir() {
        links.push(start.join("Microsoft\\Windows\\Start Menu\\Programs\\Citizen.lnk"));
    }
    for l in links {
        let mut c = std::process::Command::new("powershell");
        c.args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps(l)]);
        minecraft::hide_window(&mut c);
        let _ = c.status();
    }
    Ok(())
}
#[cfg(not(windows))]
fn shortcut(_exe: &Path) -> Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn iso() {
        let s = super::now_iso();
        assert_eq!(s.len(), 24);
        assert!(s.starts_with("20"));
    }
}
