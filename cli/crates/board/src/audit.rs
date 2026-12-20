use crate::value::{figure, object};
use json::Value;
use std::fs::File;
use std::io::{Error, Read, Seek, SeekFrom};
use std::path::Path;

const PAGE: usize = 100;
const CHUNK: u64 = 512 * 1024;
const CHUNKS: usize = 32;

fn chunk(file: &mut File, from: u64, to: u64) -> Result<Vec<u8>, Error> {
    let mut bytes = Vec::new();
    file.seek(SeekFrom::Start(from))?;
    file.take(to - from).read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn matches(line: &Value, wanted: &str) -> bool {
    let fields = line.as_object().unwrap_or_default().iter();
    let mut texts = fields.filter_map(|(_, value)| value.as_str());
    wanted.is_empty() || texts.any(|text| text.to_lowercase().contains(wanted))
}

fn taken(bytes: &[u8], (from, wanted): (u64, &str), lines: &mut Vec<Value>) -> u64 {
    let mut end = bytes.len();
    while end > 0 && lines.len() < PAGE {
        let body = &bytes[..end - usize::from(bytes[end - 1] == b'\n')];
        let start = body.iter().rposition(|byte| *byte == b'\n');
        if start.is_none() && from > 0 {
            let endless = end == bytes.len();
            return if endless { from } else { from + end as u64 };
        }
        let start = start.map_or(0, |at| at + 1);
        let line = json::parse(&String::from_utf8_lossy(&body[start..]));
        lines.extend(line.ok().filter(|line| matches(line, wanted)));
        end = start;
    }
    from + end as u64
}

fn read(file: &Path, before: Option<u64>, wanted: &str) -> Result<(Vec<Value>, u64), Error> {
    let mut open = File::open(file)?;
    let size = open.metadata()?.len();
    let mut end = before.map_or(size, |before| before.min(size));
    let mut lines = Vec::new();
    for _ in 0..CHUNKS {
        if end == 0 || lines.len() == PAGE {
            break;
        }
        let from = end.saturating_sub(CHUNK);
        let bytes = chunk(&mut open, from, end)?;
        end = taken(&bytes, (from, wanted), &mut lines);
    }
    Ok((lines, end))
}

pub fn page(file: &Path, before: Option<u64>, wanted: &str) -> Result<Value, String> {
    let wanted = wanted.trim().to_lowercase();
    let (lines, end) = match file.exists() {
        true => read(file, before, &wanted)
            .map_err(|error| format!("cannot read the audit: {error}"))?,
        false => (Vec::new(), 0),
    };
    let next = if end == 0 { Value::Null } else { figure(end) };
    Ok(object(vec![("lines", Value::Array(lines)), ("next", next)]))
}

#[cfg(test)]
mod tests;
