//! Réglages du serveur Citizen, intégrés dans l'installateur.
//! Modifie ce fichier puis envoie sur GitHub pour recompiler.

use std::path::PathBuf;

pub const SERVER_NAME: &str = "Citizen - Saison 2";
pub const SERVER_ADDRESS: &str = "mc312.boxtoplay.com:26861";

pub const MC_VERSION: &str = "1.21.1";
pub const NEOFORGE_VERSION: &str = "21.1.215";
pub const NEOFORGE_VERSION_ID: &str = "neoforge-21.1.215";
pub const JAVA_MAJOR: u32 = 21;

/// Dépôt GitHub de Citizen Updater (la dernière Release est téléchargée).
pub const UPDATER_REPO: &str = "yann62155-collab/citizenupdater";

/// Prism Launcher portable, utilisé par le Launcher Citizen quand le joueur n'a pas de launcher
/// compatible : c'est lui qui gère la connexion Microsoft (pas besoin d'application Azure).
pub const PRISM_VERSION: &str = "11.1.1";
pub fn prism_url() -> String {
    format!(
        "https://github.com/PrismLauncher/PrismLauncher/releases/download/{v}/PrismLauncher-Windows-MSVC-Portable-{v}.zip",
        v = PRISM_VERSION
    )
}

pub const SITE_URL: &str = "https://citizenrp.fr";
/// Mémoire donnée au jeu dans les profils créés (Mo).
pub const RAM_DEFAULT_MB: u32 = 6144;
pub const USER_AGENT: &str = concat!("CitizenInstaller/", env!("CARGO_PKG_VERSION"));

/// Dossier de travail : %APPDATA%\.citizen (Java, cache).
pub fn root_dir() -> PathBuf {
    appdata().join(".citizen")
}

/// %APPDATA% (Windows) ou équivalent.
pub fn appdata() -> PathBuf {
    dirs::config_dir().unwrap_or_else(|| PathBuf::from("."))
}
