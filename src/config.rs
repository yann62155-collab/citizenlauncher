//! Réglages du serveur Citizen, intégrés dans les exécutables.
//! Modifie ce fichier puis relance la compilation GitHub pour changer une valeur.

use std::path::PathBuf;

pub const SERVER_NAME: &str = "Citizen - Saison 2";
pub const SERVER_ADDRESS: &str = "mc312.boxtoplay.com:26861";

pub const MC_VERSION: &str = "1.21.1";
pub const NEOFORGE_VERSION: &str = "21.1.215";
pub const NEOFORGE_VERSION_ID: &str = "neoforge-21.1.215";
pub const JAVA_MAJOR: u32 = 21;

/// Dépôt GitHub de Citizen Updater (la dernière Release est téléchargée).
pub const UPDATER_REPO: &str = "yann62155-collab/citizenupdater";
/// Dépôt GitHub du launcher (pour que l'installateur télécharge le launcher).
pub const LAUNCHER_REPO: &str = "yann62155-collab/citizenlauncher";

/// Site Citizen.
pub const SITE_URL: &str = "https://citizenrp.fr";
pub const REGISTER_URL: &str = "https://citizenrp.fr/register";
pub const API_URL: &str = "https://citizenrp.fr/api/launcher/";
/// Si vrai, le launcher exige un compte Citizen relié pour jouer.
pub const REQUIRE_CITIZEN_ACCOUNT: bool = true;

/// ID d'application Azure (Microsoft Entra) pour la connexion Microsoft.
/// À REMPLACER par l'ID de ton application, approuvée par Mojang
/// (voir LISEZMOI.md, section « Connexion Microsoft »).
pub const MS_CLIENT_ID: &str = "00000000-0000-0000-0000-000000000000";

pub const RAM_DEFAULT_MB: u32 = 6144;
pub const USER_AGENT: &str = concat!("CitizenLauncher/", env!("CARGO_PKG_VERSION"));

/// Dossier principal : %APPDATA%\.citizen
pub fn root_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| dirs::home_dir().unwrap_or_else(|| PathBuf::from(".")))
        .join(".citizen")
}

/// Dossier de jeu du launcher Citizen (mods, options, sauvegardes).
pub fn game_dir() -> PathBuf {
    root_dir().join("jeu")
}

/// %APPDATA% (Windows) ou équivalent.
pub fn appdata() -> PathBuf {
    dirs::config_dir().unwrap_or_else(|| PathBuf::from("."))
}

pub fn ms_client_id_configured() -> bool {
    MS_CLIENT_ID != "00000000-0000-0000-0000-000000000000"
}
