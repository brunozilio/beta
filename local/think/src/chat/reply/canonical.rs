use crate::chat::python::{self, Style};
use json::Value;

fn string_end(bytes: &[u8], start: usize) -> usize {
    let mut at = start + 1;
    while let Some(byte) = bytes.get(at) {
        match byte {
            b'\\' => at += 2,
            b'"' => return at + 1,
            _ => at += 1,
        }
    }
    bytes.len()
}

fn number_end(bytes: &[u8], start: usize) -> usize {
    let rest = bytes.get(start..).unwrap_or_default();
    let length = rest
        .iter()
        .take_while(|byte| matches!(byte, b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9'));
    start + length.count()
}

fn number(token: &str) -> String {
    if token.contains(['.', 'e', 'E']) {
        return python::number(token.parse().unwrap_or(f64::NAN), true);
    }
    let digits = token.trim_start_matches('-').trim_start_matches('0');
    if digits.is_empty() {
        "0".to_string()
    } else {
        token.to_string()
    }
}

pub fn canonical(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while let Some(byte) = bytes.get(at) {
        let end = match byte {
            b' ' | b'\t' | b'\n' | b'\r' => at + 1,
            b'"' => {
                let end = string_end(bytes, at);
                if let Ok(Value::String(value)) = json::parse(text.get(at..end).unwrap_or_default())
                {
                    out.push_str(&python::quoted(&value, Style::Compact));
                }
                end
            }
            b'-' | b'0'..=b'9' => {
                let end = number_end(bytes, at);
                out.push_str(&number(text.get(at..end).unwrap_or_default()));
                end
            }
            _ => {
                let letter = text
                    .get(at..)
                    .and_then(|rest| rest.chars().next())
                    .unwrap_or(' ');
                out.push(letter);
                at + letter.len_utf8()
            }
        };
        at = end;
    }
    out
}
