const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn encode_base64(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let first = chunk[0] as u32;
        let second = chunk.get(1).copied().unwrap_or(0) as u32;
        let third = chunk.get(2).copied().unwrap_or(0) as u32;
        let packed = (first << 16) | (second << 8) | third;
        let sextet = |shift: u32| ALPHABET[(packed >> shift & 63) as usize] as char;
        text.push(sextet(18));
        text.push(sextet(12));
        text.push(match chunk.len() > 1 {
            true => sextet(6),
            false => '=',
        });
        text.push(match chunk.len() > 2 {
            true => sextet(0),
            false => '=',
        });
    }
    text
}

const NOT_A_GLYPH: u8 = 255;

const DECODE_TABLE: [u8; 256] = build_decode_table();

const fn build_decode_table() -> [u8; 256] {
    let mut table = [NOT_A_GLYPH; 256];
    let mut index = 0;
    while index < 64 {
        table[ALPHABET[index] as usize] = index as u8;
        index += 1;
    }
    table
}

fn find_sextet(glyph: u8) -> Option<u32> {
    match DECODE_TABLE[glyph as usize] {
        NOT_A_GLYPH => None,
        sextet => Some(sextet as u32),
    }
}

fn decode_group(group: &[u8], bytes: &mut Vec<u8>) -> Result<(), String> {
    let padding = group.iter().filter(|glyph| **glyph == b'=').count();
    let has_misplaced_padding = group[..4 - padding].contains(&b'=') || padding > 2;
    if has_misplaced_padding {
        return Err("base64 padding is in the wrong place".to_string());
    }
    let mut packed = 0u32;
    for glyph in &group[..4 - padding] {
        let sextet = find_sextet(*glyph)
            .ok_or_else(|| format!("base64 has an invalid character `{}`", *glyph as char))?;
        packed = (packed << 6) | sextet;
    }
    packed <<= 6 * padding as u32;
    let decoded = [(packed >> 16) as u8, (packed >> 8) as u8, packed as u8];
    bytes.extend_from_slice(&decoded[..3 - padding]);
    Ok(())
}

pub fn decode_base64(text: &str) -> Result<Vec<u8>, String> {
    let glyphs: Vec<u8> = text
        .bytes()
        .filter(|glyph| !glyph.is_ascii_whitespace())
        .collect();
    if !glyphs.len().is_multiple_of(4) {
        return Err("base64 length is not a multiple of 4".to_string());
    }
    let group_count = glyphs.len() / 4;
    let mut bytes = Vec::with_capacity(group_count * 3);
    for (index, group) in glyphs.chunks(4).enumerate() {
        let is_last = index + 1 == group_count;
        if !is_last && group.contains(&b'=') {
            return Err("base64 padding is in the wrong place".to_string());
        }
        decode_group(group, &mut bytes)?;
    }
    Ok(bytes)
}
