use std::fs;
use std::path::{Path, PathBuf};
use words::tr;

const PASTE_OPEN: &str = "[Pasted text #";
const COLLAPSE_LINES: usize = 3;
const COLLAPSE_CHARS: usize = 800;
const IMAGE_BYTES: usize = 5 * 1024 * 1024;
const IMAGE_TYPES: [(&str, &str); 5] = [
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("gif", "image/gif"),
    ("webp", "image/webp"),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub media_type: &'static str,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Default)]
pub struct Attachments {
    pastes: Vec<String>,
    images: Vec<Image>,
}

impl Attachments {
    pub fn paste(&mut self, text: &str) -> String {
        if text.lines().count() < COLLAPSE_LINES && text.chars().count() <= COLLAPSE_CHARS {
            return text.to_string();
        }
        self.pastes.push(text.to_string());
        paste_tag(self.pastes.len(), text)
    }

    pub fn image(&mut self, image: Image) -> String {
        self.images.push(image);
        image_tag(self.images.len())
    }

    pub fn expand(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(at) = rest.find(PASTE_OPEN) {
            out.push_str(&rest[..at]);
            rest = &rest[at..];
            let (shown, used) = self.tagged(rest).unwrap_or((PASTE_OPEN, PASTE_OPEN.len()));
            out.push_str(shown);
            rest = &rest[used..];
        }
        out.push_str(rest);
        out
    }

    fn tagged(&self, rest: &str) -> Option<(&str, usize)> {
        self.pastes.iter().enumerate().find_map(|(index, paste)| {
            let tag = paste_tag(index + 1, paste);
            rest.starts_with(&tag)
                .then_some((paste.as_str(), tag.len()))
        })
    }

    pub fn take_images(&mut self, text: &str) -> Vec<Image> {
        let images = std::mem::take(&mut self.images);
        self.pastes.clear();
        images
            .into_iter()
            .enumerate()
            .filter(|(index, _)| text.contains(&image_tag(index + 1)))
            .map(|(_, image)| image)
            .collect()
    }
}

fn paste_tag(number: usize, text: &str) -> String {
    let extra = text.lines().count().saturating_sub(1);
    format!("{PASTE_OPEN}{number} +{extra} lines]")
}

fn image_tag(number: usize) -> String {
    format!("[Image #{number}]")
}

pub fn media_type(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    IMAGE_TYPES
        .iter()
        .find(|(known, _)| *known == ext)
        .map(|(_, media)| *media)
}

pub fn image_path(text: &str) -> Option<PathBuf> {
    let trimmed = text.trim();
    let unquoted = trimmed
        .strip_prefix('\'')
        .and_then(|rest| rest.strip_suffix('\''))
        .or_else(|| {
            trimmed
                .strip_prefix('"')
                .and_then(|rest| rest.strip_suffix('"'))
        })
        .unwrap_or(trimmed);
    let path = PathBuf::from(unquoted.replace("\\ ", " "));
    (media_type(&path).is_some() && path.is_file()).then_some(path)
}

pub fn read_image(path: &Path) -> Result<Image, String> {
    let media_type = media_type(path)
        .ok_or_else(|| tr!("{} is not a png, jpeg, gif or webp image", path.display()))?;
    let bytes = fs::read(path).map_err(|e| tr!("cannot read {}: {}", path.display(), e))?;
    sized(Image { media_type, bytes })
}

pub fn sized(image: Image) -> Result<Image, String> {
    if image.bytes.len() > IMAGE_BYTES {
        return Err(tr!("Image is over 5 MB. Resize it and paste again.").into());
    }
    Ok(image)
}

#[cfg(test)]
mod tests;
