//! Compte Citizen (citizenrp.fr) : connexion et liaison avec le compte Minecraft.

use crate::{auth, config, net};
use anyhow::{bail, Result};
use serde_json::{json, Value};

fn call(action: &str, body: Value) -> Result<Value> {
    let r = net::client()
        .post(format!("{}?action={action}", config::API_URL))
        .json(&body)
        .send()?;
    let status = r.status();
    let v: Value = r.json().unwrap_or(Value::Null);
    if v["ok"].as_bool() != Some(true) {
        let msg = v["error"].as_str().map(String::from).unwrap_or_else(|| format!("le site a répondu {status}"));
        bail!("{msg}");
    }
    Ok(v)
}

/// Renvoie (jeton, pseudo Citizen).
pub fn login(login: &str, password: &str) -> Result<(String, String)> {
    let v = call("login", json!({ "login": login, "password": password }))?;
    Ok((v["token"].as_str().unwrap_or_default().into(), v["pseudo"].as_str().unwrap_or_default().into()))
}

/// Vérifie que le jeton Citizen est encore valable. Renvoie le pseudo et le compte Minecraft lié.
pub fn me(token: &str) -> Result<(String, Option<String>)> {
    let v = call("me", json!({ "token": token }))?;
    Ok((v["pseudo"].as_str().unwrap_or_default().into(), v["mc_name"].as_str().map(String::from)))
}

/// Relie le compte Minecraft au compte Citizen, de façon vérifiée par Mojang.
pub fn link(token: &str, session: &auth::McSession) -> Result<()> {
    let v = call("link_start", json!({ "token": token }))?;
    let server_id = v["server_id"].as_str().unwrap_or_default().to_string();
    auth::session_join(session, &server_id)?;
    call("link_finish", json!({ "token": token, "mc_name": session.name, "server_id": server_id }))?;
    Ok(())
}
