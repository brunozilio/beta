use std::collections::HashMap;

pub fn letters() -> [char; 256] {
    let mut table = ['\0'; 256];
    let mut extra = 0;
    for (byte, letter) in table.iter_mut().enumerate() {
        let kept = matches!(byte, 33..=126 | 161..=172 | 174..=255);
        let point = if kept {
            byte as u32
        } else {
            extra += 1;
            255 + extra
        };
        *letter = char::from_u32(point).unwrap_or_default();
    }
    table
}

pub fn reverse(letters: &[char; 256]) -> HashMap<char, u8> {
    let pairs = letters.iter().enumerate();
    pairs.map(|(byte, letter)| (*letter, byte as u8)).collect()
}

pub fn unmapped(word: &str, reverse: &HashMap<char, u8>) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(word.len());
    for letter in word.chars() {
        match reverse.get(&letter) {
            Some(byte) => bytes.push(*byte),
            None => bytes.extend_from_slice(letter.encode_utf8(&mut [0; 4]).as_bytes()),
        }
    }
    bytes
}
