//! Connexion Microsoft officielle (code d'appareil) -> Xbox Live -> Minecraft.
//! Le joueur doit posséder Minecraft Java Edition (achat ou Game Pass PC).

use crate::{config, net};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const DEVICE_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode";
const TOKEN_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/token";
const SCOPE: &str = "XboxLive.signin offline_access";

#[derive(Clone, Debug)]
pub struct DeviceCode {
    pub user_code: String,
    pub verification_uri: String,
    pub device_code: String,
    pub interval: u64,
    pub expires_in: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct SavedAccount {
    pub name: String,
    pub uuid: String,
    pub refresh_token: String,
    #[serde(default)]
    pub citizen_token: String,
    #[serde(default)]
    pub citizen_pseudo: String,
}

#[derive(Clone, Debug)]
pub struct McSession {
    pub name: String,
    pub uuid: String,
    pub access_token: String,
    pub xuid: String,
    pub refresh_token: String,
}

fn form_post(url: &str, form: &[(&str, &str)]) -> Result<Value> {
    let r = net::client().post(url).form(form).send()?;
    Ok(r.json()?)
}

fn json_post(url: &str, body: &Value) -> Result<(u16, Value)> {
    let r = net::client()
        .post(url)
        .header("Accept", "application/json")
        .json(body)
        .send()?;
    let code = r.status().as_u16();
    let v = r.json().unwrap_or(Value::Null);
    Ok((code, v))
}

pub fn start_device_code() -> Result<DeviceCode> {
    if !config::ms_client_id_configured() {
        bail!("le launcher n'a pas encore d'ID d'application Microsoft (MS_CLIENT_ID dans config.rs)");
    }
    let v = form_post(DEVICE_URL, &[("client_id", config::MS_CLIENT_ID), ("scope", SCOPE)])?;
    if let Some(e) = v["error_description"].as_str() {
        bail!("Microsoft : {e}");
    }
    Ok(DeviceCode {
        user_code: v["user_code"].as_str().unwrap_or_default().into(),
        verification_uri: v["verification_uri"].as_str().unwrap_or("https://www.microsoft.com/link").into(),
        device_code: v["device_code"].as_str().unwrap_or_default().into(),
        interval: v["interval"].as_u64().unwrap_or(5),
        expires_in: v["expires_in"].as_u64().unwrap_or(900),
    })
}

/// Attend que le joueur ait validé le code dans son navigateur. Renvoie (access, refresh).
pub fn wait_device_code(dc: &DeviceCode, cancel: impl Fn() -> bool) -> Result<(String, String)> {
    let start = Instant::now();
    let mut interval = dc.interval.max(2);
    loop {
        if cancel() {
            bail!("connexion annulée");
        }
        if start.elapsed() > Duration::from_secs(dc.expires_in) {
            bail!("le code a expiré, recommence");
        }
        std::thread::sleep(Duration::from_secs(interval));
        let v = form_post(
            TOKEN_URL,
            &[
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                ("client_id", config::MS_CLIENT_ID),
                ("device_code", &dc.device_code),
            ],
        )?;
        match v["error"].as_str() {
            None => {
                return Ok((
                    v["access_token"].as_str().unwrap_or_default().into(),
                    v["refresh_token"].as_str().unwrap_or_default().into(),
                ))
            }
            Some("authorization_pending") => {}
            Some("slow_down") => interval += 5,
            Some("authorization_declined") => bail!("connexion refusée"),
            Some("expired_token") => bail!("le code a expiré, recommence"),
            Some(e) => bail!("Microsoft : {}", v["error_description"].as_str().unwrap_or(e)),
        }
    }
}

pub fn refresh(refresh_token: &str) -> Result<(String, String)> {
    let v = form_post(
        TOKEN_URL,
        &[
            ("grant_type", "refresh_token"),
            ("client_id", config::MS_CLIENT_ID),
            ("refresh_token", refresh_token),
            ("scope", SCOPE),
        ],
    )?;
    if v["error"].is_string() {
        bail!("session Microsoft expirée, reconnecte-toi");
    }
    Ok((
        v["access_token"].as_str().unwrap_or_default().into(),
        v["refresh_token"].as_str().unwrap_or(refresh_token).into(),
    ))
}

/// Chaîne Xbox Live -> XSTS -> Minecraft, puis vérification de la possession du jeu.
pub fn minecraft_login(ms_access: &str, refresh_token: &str) -> Result<McSession> {
    let (_, xbl) = json_post(
        "https://user.auth.xboxlive.com/user/authenticate",
        &json!({
            "Properties": { "AuthMethod": "RPS", "SiteName": "user.auth.xboxlive.com", "RpsTicket": format!("d={ms_access}") },
            "RelyingParty": "http://auth.xboxlive.com", "TokenType": "JWT"
        }),
    )?;
    let xbl_token = xbl["Token"].as_str().context("Xbox Live a refusé la connexion")?;
    let uhs = xbl["DisplayClaims"]["xui"][0]["uhs"].as_str().unwrap_or_default().to_string();

    let (code, xsts) = json_post(
        "https://xsts.auth.xboxlive.com/xsts/authorize",
        &json!({
            "Properties": { "SandboxId": "RETAIL", "UserTokens": [xbl_token] },
            "RelyingParty": "rp://api.minecraftservices.com/", "TokenType": "JWT"
        }),
    )?;
    if code == 401 {
        let msg = match xsts["XErr"].as_u64() {
            Some(2148916233) => "ce compte Microsoft n'a pas de profil Xbox : crée-le sur xbox.com puis réessaie",
            Some(2148916235) => "Xbox Live n'est pas disponible dans ton pays",
            Some(2148916238) => "compte enfant : il doit être ajouté à une famille Microsoft par un parent",
            _ => "Xbox Live a refusé l'accès",
        };
        bail!("{msg}");
    }
    let xsts_token = xsts["Token"].as_str().context("XSTS a refusé la connexion")?;

    let (_, mc) = json_post(
        "https://api.minecraftservices.com/authentication/login_with_xbox",
        &json!({ "identityToken": format!("XBL3.0 x={uhs};{xsts_token}") }),
    )?;
    let mc_token = mc["access_token"]
        .as_str()
        .context("Minecraft a refusé la connexion (application pas encore approuvée par Mojang ?)")?
        .to_string();

    let prof = net::client()
        .get("https://api.minecraftservices.com/minecraft/profile")
        .bearer_auth(&mc_token)
        .send()?;
    if prof.status().as_u16() == 404 {
        bail!("ce compte Microsoft ne possède pas Minecraft Java Edition");
    }
    let prof: Value = prof.json()?;
    let name = prof["name"].as_str().context("profil Minecraft introuvable")?.to_string();
    let uuid = prof["id"].as_str().unwrap_or_default().to_string();

    // xuid (utile à Minecraft pour les fonctions sociales) — facultatif.
    let xuid = decode_jwt_claim(&mc_token, "xuid").unwrap_or_default();
    Ok(McSession { name, uuid, access_token: mc_token, xuid, refresh_token: refresh_token.to_string() })
}

fn decode_jwt_claim(jwt: &str, key: &str) -> Option<String> {
    let payload = jwt.split('.').nth(1)?;
    let bytes = b64url(payload)?;
    let v: Value = serde_json::from_slice(&bytes).ok()?;
    v[key].as_str().map(String::from)
}

fn b64url(s: &str) -> Option<Vec<u8>> {
    let mut out = vec![];
    let mut buf = 0u32;
    let mut bits = 0;
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'-' | b'+' => 62,
            b'_' | b'/' => 63,
            b'=' => continue,
            _ => return None,
        } as u32;
        buf = (buf << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }
    Some(out)
}

/// Rejoint une « session » Mojang avec un identifiant donné par le site Citizen :
/// le site vérifie ensuite auprès de Mojang que c'est bien ce compte (sans voir le jeton).
pub fn session_join(s: &McSession, server_id: &str) -> Result<()> {
    let r = net::client()
        .post("https://sessionserver.mojang.com/session/minecraft/join")
        .json(&json!({ "accessToken": s.access_token, "selectedProfile": s.uuid, "serverId": server_id }))
        .send()?;
    if !r.status().is_success() {
        bail!("Mojang a refusé la vérification du compte ({})", r.status());
    }
    Ok(())
}

fn accounts_path() -> PathBuf {
    config::root_dir().join("compte.json")
}

pub fn load_account() -> Option<SavedAccount> {
    let s = std::fs::read_to_string(accounts_path()).ok()?;
    serde_json::from_str(&s).ok()
}

pub fn save_account(a: &SavedAccount) -> Result<()> {
    std::fs::create_dir_all(config::root_dir())?;
    std::fs::write(accounts_path(), serde_json::to_string_pretty(a)?)?;
    Ok(())
}

pub fn forget_account() {
    let _ = std::fs::remove_file(accounts_path());
}

#[cfg(test)]
mod tests {
    #[test]
    fn b64() {
        assert_eq!(super::b64url("eyJ4dWlkIjoiMTIzIn0").unwrap(), br#"{"xuid":"123"}"#.to_vec());
    }
}
