use std::fs;
use std::path::{Path, PathBuf};
use sys::tr;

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
        let lines = text.lines().count();
        if lines < COLLAPSE_LINES && text.chars().count() <= COLLAPSE_CHARS {
            return text.to_string();
        }
        self.pastes.push(text.to_string());
        let extra = lines.saturating_sub(1);
        format!("{} +{extra} lines]", paste_tag(self.pastes.len()))
    }

    pub fn image(&mut self, image: Image) -> String {
        self.images.push(image);
        image_tag(self.images.len())
    }

    pub fn expand(&self, text: &str) -> String {
        let mut out = text.to_string();
        for (index, paste) in self.pastes.iter().enumerate() {
            let tag = paste_tag(index + 1);
            let Some(start) = out.find(&tag) else {
                continue;
            };
            let end = out[start..]
                .find(']')
                .map_or(out.len(), |at| start + at + 1);
            out.replace_range(start..end, paste);
        }
        out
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

fn paste_tag(number: usize) -> String {
    format!("[Pasted text #{number}")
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
mod tests {
    use super::*;

    fn png(bytes: &[u8]) -> Image {
        Image {
            media_type: "image/png",
            bytes: bytes.to_vec(),
        }
    }

    #[test]
    fn short_pastes_stay_inline_and_long_ones_collapse() {
        let mut attachments = Attachments::default();
        assert_eq!(attachments.paste("one\ntwo"), "one\ntwo");
        let long = "a\nb\nc\nd";
        let tag = attachments.paste(long);
        assert_eq!(tag, "[Pasted text #1 +3 lines]");
        assert_eq!(
            attachments.expand(&format!("see {tag} ok")),
            "see a\nb\nc\nd ok"
        );
        assert_eq!(
            attachments.paste(&"x".repeat(900)),
            "[Pasted text #2 +0 lines]"
        );
    }

    #[test]
    fn only_images_still_named_in_the_text_are_sent() {
        let mut attachments = Attachments::default();
        let first = attachments.image(png(b"1"));
        attachments.image(png(b"2"));
        assert_eq!(first, "[Image #1]");
        assert_eq!(attachments.take_images("look [Image #1]"), vec![png(b"1")]);
        assert!(attachments.take_images("[Image #2]").is_empty());
    }

    #[test]
    fn dropped_image_paths_are_recognised_with_quotes_and_escapes() {
        let dir = std::env::temp_dir().join(format!(
            "{}-attach-{}",
            sys::brand::name(),
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("my shot.PNG");
        fs::write(&file, b"png").unwrap();
        let escaped = file.display().to_string().replace(' ', "\\ ");
        assert_eq!(image_path(&escaped), Some(file.clone()));
        assert_eq!(
            image_path(&format!("'{}'", file.display())),
            Some(file.clone())
        );
        assert_eq!(image_path("notes.txt"), None);
        assert_eq!(read_image(&file).unwrap().media_type, "image/png");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn images_over_five_megabytes_are_refused() {
        assert!(sized(png(&vec![0; IMAGE_BYTES + 1])).is_err());
    }
}
