//! État du serveur (protocole « Server List Ping » de Minecraft) et chroniques du site.

use crate::{config, net};
use serde_json::Value;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct ServerStatus {
    pub online: u32,
    pub max: u32,
}

fn varint(mut v: i32, out: &mut Vec<u8>) {
    loop {
        let mut b = (v & 0x7f) as u8;
        v = ((v as u32) >> 7) as i32;
        if v != 0 {
            b |= 0x80;
        }
        out.push(b);
        if v == 0 {
            break;
        }
    }
}

fn read_varint(s: &mut impl Read) -> Option<i32> {
    let mut res = 0i32;
    for i in 0..5 {
        let mut b = [0u8];
        s.read_exact(&mut b).ok()?;
        res |= ((b[0] & 0x7f) as i32) << (7 * i);
        if b[0] & 0x80 == 0 {
            return Some(res);
        }
    }
    None
}

/// Interroge le serveur Citizen. `None` = hors ligne ou injoignable.
pub fn ping() -> Option<ServerStatus> {
    let (host, port) = config::SERVER_ADDRESS.rsplit_once(':')?;
    let port: u16 = port.parse().ok()?;
    let addr = (host, port).to_socket_addrs().ok()?.next()?;
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(4)).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(4))).ok()?;
    let mut body = vec![0x00];
    varint(767, &mut body); // protocole 1.21.1
    varint(host.len() as i32, &mut body);
    body.extend_from_slice(host.as_bytes());
    body.extend_from_slice(&port.to_be_bytes());
    varint(1, &mut body);
    let mut pkt = vec![];
    varint(body.len() as i32, &mut pkt);
    pkt.extend(body);
    pkt.extend_from_slice(&[0x01, 0x00]); // requête de statut
    s.write_all(&pkt).ok()?;
    let _len = read_varint(&mut s)?;
    let _id = read_varint(&mut s)?;
    let n = read_varint(&mut s)? as usize;
    let mut buf = vec![0u8; n];
    s.read_exact(&mut buf).ok()?;
    let v: Value = serde_json::from_slice(&buf).ok()?;
    Some(ServerStatus {
        online: v["players"]["online"].as_u64().unwrap_or(0) as u32,
        max: v["players"]["max"].as_u64().unwrap_or(0) as u32,
    })
}

#[derive(Clone, Debug)]
pub struct News {
    pub title: String,
    pub date: String,
    pub text: String,
}

/// Chroniques publiées sur citizenrp.fr (fichier citizen-comptes/actualites.json).
pub fn news() -> Vec<News> {
    let url = format!("{}?action=news", config::API_URL);
    let v = net::get_json(&url).unwrap_or(Value::Null);
    let list: Vec<News> = v["news"]
        .as_array()
        .into_iter()
        .flatten()
        .take(4)
        .map(|n| News {
            title: n["titre"].as_str().unwrap_or_default().into(),
            date: n["date"].as_str().unwrap_or_default().into(),
            text: n["texte"].as_str().unwrap_or_default().into(),
        })
        .collect();
    if list.is_empty() {
        vec![News {
            title: "Bienvenue dans le royaume".into(),
            date: String::new(),
            text: "Connecte ton compte, clique sur Jouer : les mods se mettent à jour tout seuls.".into(),
        }]
    } else {
        list
    }
}
