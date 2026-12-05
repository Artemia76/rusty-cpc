//! Encodeur PNG minimal (RGB 8 bits, zlib) pour les captures d'écran. CD-HOT-005.

use alloc::vec::Vec;

/// CRC-32 (polynôme 0xEDB88320) des segments PNG.
fn crc32(parts: &[&[u8]]) -> u32 {
    let mut c = !0u32;
    for &b in parts.iter().flat_map(|p| p.iter()) {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
        }
    }
    !c
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    out.extend_from_slice(&crc32(&[kind, data]).to_be_bytes());
}

/// Image `w` × `h` de pixels 0x00RRGGBB → fichier PNG.
pub fn encode(pixels: &[u32], w: usize, h: usize) -> Vec<u8> {
    let mut raw = Vec::with_capacity(h * (1 + 3 * w));
    for row in pixels.chunks_exact(w).take(h) {
        raw.push(0); // filtre « aucun »
        for &p in row {
            raw.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, p as u8]);
        }
    }
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&(w as u32).to_be_bytes());
    ihdr.extend_from_slice(&(h as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]); // 8 bits, RGB, deflate, filtres standard, sans entrelacement
    let mut out = Vec::from(&b"\x89PNG\r\n\x1a\n"[..]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &miniz_oxide::deflate::compress_to_vec_zlib(&raw, 6));
    chunk(&mut out, b"IEND", &[]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    /// Vérifie : CD-HOT-005
    #[test]
    fn png_round_trip() {
        assert_eq!(crc32(&[b"IEND"]), 0xAE42_6082, "CRC du segment IEND standard");
        let (w, h) = (768, 560);
        let mut img = vec![0x00_00_00_80u32; w * h];
        img[0] = 0x00_FF_80_01;
        img[w * h - 1] = 0x00_12_34_56;
        let png = encode(&img, w, h);
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(&png[12..16], b"IHDR");
        assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), 768);
        assert_eq!(u32::from_be_bytes(png[20..24].try_into().unwrap()), 560);
        assert!(png.len() < 20_000, "image unie : bien compressée ({} octets)", png.len());
        // IDAT décompressé : lignes filtre 0 + RGB
        let len = u32::from_be_bytes(png[33..37].try_into().unwrap()) as usize;
        assert_eq!(&png[37..41], b"IDAT");
        let raw = miniz_oxide::inflate::decompress_to_vec_zlib(&png[41..41 + len]).unwrap();
        assert_eq!(raw.len(), h * (1 + 3 * w));
        assert_eq!(&raw[..4], &[0, 0xFF, 0x80, 0x01]);
        assert_eq!(&raw[raw.len() - 3..], &[0x12, 0x34, 0x56]);
        assert_eq!(&png[png.len() - 8..png.len() - 4], b"IEND");
    }
}
