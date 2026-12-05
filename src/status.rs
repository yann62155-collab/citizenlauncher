//! État du serveur Citizen (protocole « Server List Ping » de Minecraft).

use crate::config;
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
    ping_address(config::SERVER_ADDRESS)
}

/// Interroge un serveur « hôte:port » (port 25565 par défaut).
pub fn ping_address(address: &str) -> Option<ServerStatus> {
    let (host, port) = match address.rsplit_once(':') {
        Some((h, p)) => (h, p.parse::<u16>().ok()?),
        None => (address, 25565),
    };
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

