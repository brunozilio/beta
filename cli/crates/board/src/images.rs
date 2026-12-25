use crate::board::{Asked, Board, Reply};
use crate::card::Card;
use crate::mapping;
use crate::people::Person;
use crate::store::private_folder;
use crate::value::{list, object, string, text};
use crate::web::asked;
use encoding::base64::{decode, encode};
use json::Value;
use sdk::ports::Random;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

const FOLDER: &str = "images";
const MOST: usize = 5;
const LARGEST: usize = toolbox::prototype::PICTURE as usize;
const LONGEST: usize = 25 * 1024 * 1024;
const ROUTE: &str = "/image";
const KINDS: [(&str, &str); 6] = [
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("gif", "image/gif"),
    ("webp", "image/webp"),
    ("mp4", "video/mp4"),
    ("webm", "video/webm"),
];
const MP4: [&[u8]; 9] = [
    b"isom", b"iso2", b"iso4", b"iso5", b"iso6", b"mp41", b"mp42", b"avc1", b"M4V\x20",
];

pub(crate) fn kind(bytes: &[u8]) -> Option<&'static str> {
    let webp = bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP");
    match bytes {
        _ if bytes.starts_with(b"\x89PNG\r\n\x1a\n") => Some("png"),
        _ if bytes.starts_with(&[0xff, 0xd8, 0xff]) => Some("jpg"),
        _ if bytes.starts_with(b"GIF8") => Some("gif"),
        _ if webp => Some("webp"),
        _ => None,
    }
}

fn film(bytes: &[u8]) -> Option<&'static str> {
    let boxed = bytes.get(4..8) == Some(b"ftyp");
    let brand = bytes.get(8..12).unwrap_or_default();
    if boxed && MP4.contains(&brand) {
        return Some("mp4");
    }
    let head = bytes.get(..64).unwrap_or(bytes);
    let webm =
        head.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]) && head.windows(4).any(|each| each == b"webm");
    webm.then_some("webm")
}

fn media(name: &str) -> &'static str {
    let ending = name.rsplit('.').next().unwrap_or("");
    let found = KINDS.iter().find(|(each, _)| *each == ending);
    found.map_or("application/octet-stream", |(_, media)| *media)
}

pub(crate) fn shelf(data: &Path, id: &str) -> PathBuf {
    data.join(FOLDER).join(id)
}

pub fn checked(bytes: Vec<u8>) -> Result<Vec<u8>, String> {
    if bytes.len() > LARGEST {
        return Err("that image is over 5 MB; send a smaller one".to_string());
    }
    match kind(&bytes) {
        Some(_) => Ok(bytes),
        None => Err("send a PNG, JPEG, GIF or WebP image".to_string()),
    }
}

pub fn capture(bytes: Vec<u8>) -> Result<Vec<u8>, String> {
    if film(&bytes).is_none() {
        return checked(bytes);
    }
    match bytes.len() > LONGEST {
        true => Err("that video is over 25 MB; record a shorter one".to_string()),
        false => Ok(bytes),
    }
}

pub fn read(body: &Value) -> Result<Vec<Vec<u8>>, String> {
    let given = list(body, "images");
    if given.len() > MOST {
        return Err(format!("send {MOST} images at most"));
    }
    let each = |image: &Value| checked(decode(image.as_str().unwrap_or("")).unwrap_or_default());
    given.iter().map(each).collect()
}

pub fn keep(
    (data, id): (&Path, &str),
    random: &dyn Random,
    images: &[Vec<u8>],
) -> Result<Vec<String>, String> {
    let folder = shelf(data, id);
    if !images.is_empty() {
        private_folder(&folder)?;
    }
    let each = |bytes: &Vec<u8>| {
        let name = format!(
            "{}.{}",
            random.uuid(),
            kind(bytes).or_else(|| film(bytes)).unwrap_or("bin")
        );
        let file = folder.join(&name);
        let mut options = OpenOptions::new();
        let opened = options.write(true).create_new(true).mode(0o600).open(&file);
        let written = opened.and_then(|mut opened| opened.write_all(bytes));
        written.map_err(|error| format!("cannot write {}: {error}", file.display()))?;
        Ok(name)
    };
    images.iter().map(each).collect()
}

pub fn names(value: &Value) -> Vec<String> {
    let each = list(value, "images").iter().filter_map(Value::as_str);
    each.map(str::to_string).collect()
}

pub fn named(images: &[String]) -> Value {
    Value::Array(images.iter().map(string).collect())
}

pub fn sent((data, id): (&Path, &str), images: &[String]) -> Result<Vec<Value>, String> {
    let each = |name: &String| {
        let file = shelf(data, id).join(name);
        let bytes = fs::read(&file)
            .map_err(|error| format!("cannot read the image {}: {error}", file.display()))?;
        Ok(object(vec![
            ("type", string(media(name))),
            ("data", string(encode(&bytes))),
        ]))
    };
    images.iter().map(each).collect()
}

pub fn forget(data: &Path, id: &str) {
    let _ = fs::remove_dir_all(shelf(data, id));
}

pub fn dropped((data, id): (&Path, &str), images: &[String]) {
    for name in images.iter().filter(|name| !name.contains(['/', '\\'])) {
        let _ = fs::remove_file(shelf(data, id).join(name));
    }
}

fn holds(card: &Card, name: &str) -> bool {
    let within = |value: &Value| names(value).iter().any(|each| each == name);
    let captured = mapping::pictures(card).iter().any(|each| each == name);
    within(&card.0) || card.items().iter().any(within) || captured
}

impl Board {
    pub(crate) fn pictured(&self, wanted: &Asked, person: &Person) -> Option<Reply> {
        let inside = wanted.path.strip_prefix("/api/cards/")?;
        let id = inside.strip_suffix(ROUTE)?;
        if wanted.method != "GET" || !person.may("GET /api/cards/:id/image") {
            return None;
        }
        let card = self.flow.store.get(id).filter(|card| person.sees(card))?;
        let name = asked(wanted.query, "name").filter(|name| holds(&card, name))?;
        let bytes = fs::read(shelf(&self.flow.data, text(&card.0, "id")).join(&name)).ok()?;
        Some(Reply {
            status: 200,
            kind: media(&name),
            body: bytes,
            lasting: false,
        })
    }
}

#[cfg(test)]
mod tests;
