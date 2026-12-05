//! Ajoute le serveur Citizen en tête de la liste multijoueur (servers.dat, NBT non compressé).

use crate::config;
use anyhow::Result;
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub name: String,
    pub ip: String,
}

fn put_str(b: &mut Vec<u8>, s: &str) {
    b.extend_from_slice(&(s.len() as u16).to_be_bytes());
    b.extend_from_slice(s.as_bytes());
}

pub fn encode(entries: &[Entry]) -> Vec<u8> {
    let mut b = vec![10u8]; // TAG_Compound racine
    put_str(&mut b, "");
    b.push(9); // TAG_List "servers"
    put_str(&mut b, "servers");
    b.push(10);
    b.extend_from_slice(&(entries.len() as i32).to_be_bytes());
    for e in entries {
        b.push(8);
        put_str(&mut b, "name");
        put_str(&mut b, &e.name);
        b.push(8);
        put_str(&mut b, "ip");
        put_str(&mut b, &e.ip);
        b.push(0);
    }
    b.push(0);
    b
}

/// Lecteur NBT minimal : récupère seulement name/ip de chaque serveur.
pub fn decode(data: &[u8]) -> Option<Vec<Entry>> {
    struct R<'a>(&'a [u8], usize);
    impl R<'_> {
        fn u8(&mut self) -> Option<u8> {
            let v = *self.0.get(self.1)?;
            self.1 += 1;
            Some(v)
        }
        fn take(&mut self, n: usize) -> Option<&[u8]> {
            let s = self.0.get(self.1..self.1 + n)?;
            self.1 += n;
            Some(s)
        }
        fn i32(&mut self) -> Option<i32> {
            Some(i32::from_be_bytes(self.take(4)?.try_into().ok()?))
        }
        fn string(&mut self) -> Option<String> {
            let n = u16::from_be_bytes(self.take(2)?.try_into().ok()?) as usize;
            Some(String::from_utf8_lossy(self.take(n)?).to_string())
        }
        fn skip(&mut self, t: u8) -> Option<()> {
            match t {
                1 => { self.take(1)?; }
                2 => { self.take(2)?; }
                3 | 5 => { self.take(4)?; }
                4 | 6 => { self.take(8)?; }
                7 => { let n = self.i32()? as usize; self.take(n)?; }
                8 => { self.string()?; }
                9 => { let et = self.u8()?; let n = self.i32()?; for _ in 0..n { self.skip(et)?; } }
                10 => loop { let t = self.u8()?; if t == 0 { break; } self.string()?; self.skip(t)?; },
                11 => { let n = self.i32()? as usize; self.take(n * 4)?; }
                12 => { let n = self.i32()? as usize; self.take(n * 8)?; }
                _ => return None,
            }
            Some(())
        }
    }
    let mut r = R(data, 0);
    if r.u8()? != 10 {
        return None;
    }
    r.string()?;
    let mut out = vec![];
    loop {
        let t = r.u8()?;
        if t == 0 {
            break;
        }
        let name = r.string()?;
        if t == 9 && name == "servers" {
            let et = r.u8()?;
            let n = r.i32()?;
            for _ in 0..n {
                if et != 10 {
                    r.skip(et)?;
                    continue;
                }
                let mut e = Entry { name: String::new(), ip: String::new() };
                loop {
                    let ft = r.u8()?;
                    if ft == 0 {
                        break;
                    }
                    let fname = r.string()?;
                    if ft == 8 && (fname == "name" || fname == "ip") {
                        let v = r.string()?;
                        if fname == "name" { e.name = v } else { e.ip = v }
                    } else {
                        r.skip(ft)?;
                    }
                }
                out.push(e);
            }
        } else {
            r.skip(t)?;
        }
    }
    Some(out)
}

/// Met un serveur en premier dans servers.dat du dossier de jeu (garde les autres serveurs).
pub fn add_server(game_dir: &Path, name: &str, address: &str) -> Result<()> {
    std::fs::create_dir_all(game_dir)?;
    let p = game_dir.join("servers.dat");
    let mut list = std::fs::read(&p).ok().and_then(|d| decode(&d)).unwrap_or_default();
    list.retain(|e| !e.ip.eq_ignore_ascii_case(address));
    list.insert(0, Entry { name: name.into(), ip: address.into() });
    std::fs::write(&p, encode(&list))?;
    Ok(())
}

/// Met Citizen en premier dans servers.dat du dossier de jeu (garde les autres serveurs).
pub fn add_citizen(game_dir: &Path) -> Result<()> {
    add_server(game_dir, config::SERVER_NAME, config::SERVER_ADDRESS)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip() {
        let l = vec![Entry { name: "A".into(), ip: "a:1".into() }, Entry { name: "Bé".into(), ip: "b".into() }];
        assert_eq!(decode(&encode(&l)).unwrap(), l);
    }
}
