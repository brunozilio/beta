use crate::files::{self, fresh_key};
use crate::value::{object, string, text};
use access::Profile;
use json::Value;
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

const FILE: &str = "profiles.json";
const PHOTOS: &str = "photos";
const LONGEST_ID: usize = 200;
const LONGEST_NAME: usize = 64;
const LARGEST: usize = 1024 * 1024;
const KINDS: [&str; 3] = ["png", "jpg", "webp"];

fn read(value: &Value) -> Option<Profile> {
    let (id, name, photo) = (text(value, "id"), text(value, "name"), text(value, "photo"));
    let email = text(value, "email");
    let found = Profile {
        id: id.to_string(),
        name: name.to_string(),
        photo: photo.to_string(),
        email: email.to_string(),
        language: text(value, "language").to_string(),
    };
    let kept = photo.is_empty() || stamped(photo);
    (!id.is_empty() && held(&found) && kept).then_some(found)
}

fn held(profile: &Profile) -> bool {
    let kept = [
        &profile.name,
        &profile.photo,
        &profile.email,
        &profile.language,
    ];
    kept.iter().any(|each| !each.is_empty())
}

fn value(profile: &Profile) -> Value {
    object(vec![
        ("id", string(profile.id.as_str())),
        ("name", string(profile.name.as_str())),
        ("photo", string(profile.photo.as_str())),
        ("email", string(profile.email.as_str())),
        ("language", string(profile.language.as_str())),
    ])
}

fn stamped(photo: &str) -> bool {
    let Some((key, kind)) = photo.split_once('.') else {
        return false;
    };
    files::is_key(key) && KINDS.contains(&kind)
}

fn shelf(home: &Path) -> PathBuf {
    files::folder(home).join(PHOTOS)
}

pub fn all(home: &Path) -> Vec<Profile> {
    let kept = files::load(home, FILE);
    let list = kept.as_array().unwrap_or_default();
    list.iter().filter_map(read).collect()
}

fn changed(home: &Path, id: &str, change: impl FnOnce(&mut Profile)) -> Result<String, String> {
    if id.is_empty() || id.chars().count() > LONGEST_ID {
        return Err(format!("a person's id is 1 to {LONGEST_ID} characters"));
    }
    let _changing = files::changing(home, FILE)?;
    let mut profiles = all(home);
    let at = match profiles.iter().position(|each| each.id == id) {
        Some(at) => at,
        None => {
            profiles.push(Profile {
                id: id.to_string(),
                ..Profile::default()
            });
            profiles.len() - 1
        }
    };
    let before = profiles[at].photo.clone();
    change(&mut profiles[at]);
    profiles.retain(held);
    let kept = Value::Array(profiles.iter().map(value).collect());
    files::store(home, FILE, &kept)?;
    Ok(before)
}

fn drop_photo(home: &Path, photo: &str) {
    if stamped(photo) {
        let _ = fs::remove_file(shelf(home).join(photo));
    }
}

pub fn present(home: &Path, id: &str, name: &str) -> Result<(), String> {
    let name = name.trim();
    let plain = !name.chars().any(char::is_control);
    if name.chars().count() > LONGEST_NAME || !plain {
        return Err(format!(
            "a display name is up to {LONGEST_NAME} characters on one line"
        ));
    }
    changed(home, id, |profile| profile.name = name.to_string()).map(|_| ())
}

pub fn mail(home: &Path, id: &str, email: &str) -> Result<(), String> {
    let email = access::email(email)?;
    changed(home, id, |profile| profile.email = email).map(|_| ())
}

pub fn speak(home: &Path, id: &str, language: &str) -> Result<(), String> {
    if language.len() != 2 || !language.bytes().all(|each| each.is_ascii_lowercase()) {
        return Err("a language is a code of two letters, such as en".to_string());
    }
    changed(home, id, |profile| profile.language = language.to_string()).map(|_| ())
}

fn written(home: &Path, bytes: &[u8], kind: &str) -> Result<String, String> {
    if bytes.is_empty() || bytes.len() > LARGEST || !KINDS.contains(&kind) {
        return Err("a photo is a PNG, JPEG or WebP image of 1 MB at most".to_string());
    }
    let folder = shelf(home);
    let made = DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&folder);
    made.map_err(|error| format!("cannot create {}: {error}", folder.display()))?;
    let photo = format!("{}.{kind}", fresh_key()?);
    let file = folder.join(&photo);
    let mut options = OpenOptions::new();
    let opened = options.write(true).create_new(true).mode(0o600).open(&file);
    let done = opened.and_then(|mut opened| opened.write_all(bytes));
    done.map_err(|error| format!("cannot write {}: {error}", file.display()))?;
    Ok(photo)
}

pub fn portray(home: &Path, id: &str, photo: Option<(&[u8], &str)>) -> Result<(), String> {
    let fresh = match photo {
        Some((bytes, kind)) => written(home, bytes, kind)?,
        None => String::new(),
    };
    let kept = fresh.clone();
    match changed(home, id, move |profile| profile.photo = kept) {
        Ok(before) => {
            drop_photo(home, &before);
            Ok(())
        }
        Err(why) => {
            drop_photo(home, &fresh);
            Err(why)
        }
    }
}

pub fn photo(home: &Path, id: &str) -> Option<Vec<u8>> {
    let found = all(home).into_iter().find(|each| each.id == id)?;
    stamped(&found.photo).then_some(())?;
    fs::read(shelf(home).join(&found.photo)).ok()
}

pub fn forget(home: &Path, id: &str) -> Result<(), String> {
    let before = changed(home, id, |profile| {
        profile.name.clear();
        profile.photo.clear();
        profile.email.clear();
        profile.language.clear();
    })?;
    drop_photo(home, &before);
    Ok(())
}

#[cfg(test)]
mod tests;
