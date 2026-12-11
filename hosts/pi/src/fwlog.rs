//! Journal du firmware VideoCore (messages horodatés de `start4.elf`), pour mesurer le démarrage
//! avant le noyau. Format lu par l'outil `vclog` de Raspberry Pi. CD-PIS-010.

const LOG_ID: u32 = 0x564c_4f47;
const MSG_ID: u32 = 0x5353_454d;
/// Taille de la table des journaux : 8 mots de remplissage, puis types et adresses.
const TOC_LEN: usize = 56;
const MSG_ADDR: usize = 44;

fn word(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// Messages (temps en µs depuis le départ du VideoCore, texte) du journal dont la table est à `toc`, lus par `read(adresse, longueur)`.
pub fn messages(read: &dyn Fn(u32, usize) -> Option<Vec<u8>>, toc: u32) -> Result<Vec<(u32, String)>, String> {
    let t = read(toc, TOC_LEN).ok_or("table illisible")?;
    if word(&t, 0) != Some(LOG_ID) {
        return Err("pas de journal du firmware".into());
    }
    let hdr_addr = word(&t, MSG_ADDR).ok_or("table courte")?;
    let h = read(hdr_addr, 20).ok_or("en-tête illisible")?;
    let [id, start, end, write, first] = [0, 4, 8, 12, 16].map(|o| word(&h, o).unwrap_or(0));
    if id != MSG_ID || end <= start || !(start..end).contains(&write) || !(start..end).contains(&first) {
        return Err("en-tête des messages invalide".into());
    }
    let buf = read(start, (end - start) as usize).ok_or("messages illisibles")?;
    let n = buf.len();
    let at = |i: usize| buf[i % n];
    let mut out = Vec::new();
    let (mut pos, stop) = ((first - start) as usize, (write - start) as usize);
    while pos != stop && out.len() < 10_000 {
        let e: Vec<u8> = (0..8).map(|k| at(pos + k)).collect();
        let time = u32::from_le_bytes([e[0], e[1], e[2], e[3]]);
        let size = u16::from_le_bytes([e[6], e[7]]) as usize;
        if size < 12 || size > n {
            return Err(format!("message invalide en {pos}"));
        }
        // charge utile : 4 octets inconnus, puis le texte
        let text: Vec<u8> = (12..size).map(|k| at(pos + k)).take_while(|&c| c != 0).collect();
        out.push((time, String::from_utf8_lossy(&text).trim_end().to_string()));
        pos = (pos + size) % n;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Vérifie : CD-PIS-010
    #[test]
    fn firmware_messages() {
        // mémoire simulée : table en 0x1000, en-tête en 0x2000, tampon circulaire de 64 octets en 0x3000
        let mut mem = vec![0u8; 0x4000];
        let put = |m: &mut Vec<u8>, at: usize, v: u32| m[at..at + 4].copy_from_slice(&v.to_le_bytes());
        put(&mut mem, 0x1000, LOG_ID);
        put(&mut mem, 0x1000 + MSG_ADDR, 0x2000);
        let entry = |time: u32, text: &str| {
            let mut e = time.to_le_bytes().to_vec();
            e.extend_from_slice(&0u16.to_le_bytes());
            e.extend_from_slice(&((12 + text.len()) as u16).to_le_bytes());
            e.extend_from_slice(&[0; 4]);
            e.extend_from_slice(text.as_bytes());
            e
        };
        // 1er message à cheval sur la fin du tampon
        let a = entry(1234, "brfs: config.txt");
        let b = entry(2500, "Starting OS");
        let first = 40usize;
        let mut ring = vec![0u8; 64];
        for (i, &c) in a.iter().chain(b.iter()).enumerate() {
            ring[(first + i) % 64] = c;
        }
        mem[0x3000..0x3000 + 64].copy_from_slice(&ring);
        let write = (first + a.len() + b.len()) % 64;
        for (k, v) in [MSG_ID, 0x3000, 0x3000 + 64, 0x3000 + write as u32, 0x3000 + first as u32].into_iter().enumerate() {
            put(&mut mem, 0x2000 + 4 * k, v);
        }
        let read = |addr: u32, len: usize| mem.get(addr as usize..addr as usize + len).map(<[u8]>::to_vec);
        assert_eq!(messages(&read, 0x1000).unwrap(), [(1234, "brfs: config.txt".into()), (2500, "Starting OS".into())]);
        let none = |_: u32, len: usize| Some(vec![0; len]);
        assert!(messages(&none, 0).is_err(), "sans journal");
    }
}
