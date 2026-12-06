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

/// Cherche l'enregistrement DNS `_minecraft._tcp.<hôte>` (comme le jeu) : renvoie (cible, port).
pub fn resolve_srv(host: &str) -> Option<(String, u16)> {
    use std::net::UdpSocket;
    let name = format!("_minecraft._tcp.{host}");
    let id: u16 = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.subsec_nanos() & 0xffff) as u16;
    let mut q = vec![];
    q.extend_from_slice(&id.to_be_bytes());
    q.extend_from_slice(&[0x01, 0x00, 0, 1, 0, 0, 0, 0, 0, 0]);
    for part in name.split('.') {
        if part.is_empty() || part.len() > 63 {
            return None;
        }
        q.push(part.len() as u8);
        q.extend_from_slice(part.as_bytes());
    }
    q.extend_from_slice(&[0, 0, 33, 0, 1]); // type SRV, classe IN
    for dns in ["1.1.1.1:53", "8.8.8.8:53", "9.9.9.9:53"] {
        let Ok(sock) = UdpSocket::bind("0.0.0.0:0") else { continue };
        let _ = sock.set_read_timeout(Some(Duration::from_secs(2)));
        if sock.send_to(&q, dns).is_err() {
            continue;
        }
        let mut buf = [0u8; 1024];
        let Ok(n) = sock.recv(&mut buf) else { continue };
        if let Some(r) = parse_srv(&buf[..n], id) {
            return Some(r);
        }
        return None; // le DNS a répondu : pas d'enregistrement SRV
    }
    None
}

fn read_name(b: &[u8], mut i: usize) -> Option<(String, usize)> {
    let mut labels = vec![];
    let mut end = None;
    for _ in 0..64 {
        let len = *b.get(i)? as usize;
        if len == 0 {
            return Some((labels.join("."), end.unwrap_or(i + 1)));
        }
        if len & 0xc0 == 0xc0 {
            let ptr = ((len & 0x3f) << 8) | *b.get(i + 1)? as usize;
            end.get_or_insert(i + 2);
            i = ptr;
            continue;
        }
        labels.push(String::from_utf8_lossy(b.get(i + 1..i + 1 + len)?).to_string());
        i += 1 + len;
    }
    None
}

fn parse_srv(b: &[u8], id: u16) -> Option<(String, u16)> {
    if b.len() < 12 || u16::from_be_bytes([b[0], b[1]]) != id {
        return None;
    }
    let qd = u16::from_be_bytes([b[4], b[5]]);
    let an = u16::from_be_bytes([b[6], b[7]]);
    let mut i = 12;
    for _ in 0..qd {
        i = read_name(b, i)?.1 + 4;
    }
    for _ in 0..an {
        i = read_name(b, i)?.1;
        let typ = u16::from_be_bytes([*b.get(i)?, *b.get(i + 1)?]);
        let rdlen = u16::from_be_bytes([*b.get(i + 8)?, *b.get(i + 9)?]) as usize;
        let rd = i + 10;
        if typ == 33 {
            let port = u16::from_be_bytes([*b.get(rd + 4)?, *b.get(rd + 5)?]);
            let target = read_name(b, rd + 6)?.0;
            return Some((target.trim_end_matches('.').to_string(), port));
        }
        i = rd + rdlen;
    }
    None
}

/// Interroge un serveur « hôte:port ». Sans port : enregistrement SRV du jeu, sinon 25565.
pub fn ping_address(address: &str) -> Option<ServerStatus> {
    let (host, port): (String, u16) = match address.rsplit_once(':') {
        Some((h, p)) => (h.to_string(), p.parse::<u16>().ok()?),
        None => resolve_srv(address).unwrap_or((address.to_string(), 25565)),
    };
    let host = host.as_str();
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


#[cfg(test)]
mod tests {
    #[test]
    fn lit_une_reponse_srv() {
        // Réponse DNS fabriquée : _minecraft._tcp.exemple.fr -> mc5.exemple.fr:26000
        let mut b = vec![0x12, 0x34, 0x81, 0x80, 0, 1, 0, 1, 0, 0, 0, 0];
        for p in ["_minecraft", "_tcp", "exemple", "fr"] {
            b.push(p.len() as u8);
            b.extend_from_slice(p.as_bytes());
        }
        b.extend_from_slice(&[0, 0, 33, 0, 1]);
        b.extend_from_slice(&[0xc0, 12, 0, 33, 0, 1, 0, 0, 1, 0]);
        let mut rd = vec![0, 0, 0, 5, 0x65, 0x90];
        for p in ["mc5", "exemple", "fr"] {
            rd.push(p.len() as u8);
            rd.extend_from_slice(p.as_bytes());
        }
        rd.push(0);
        b.extend_from_slice(&(rd.len() as u16).to_be_bytes());
        b.extend_from_slice(&rd);
        assert_eq!(super::parse_srv(&b, 0x1234), Some(("mc5.exemple.fr".to_string(), 26000)));
    }
}
