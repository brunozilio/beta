use crate::console::Picture;
use builtin::hooks::guardrails::keep_out_of_git;
use sdk::Image;
use sdk::ports::Files;

const NOTE: &str = "The person pasted images into this message. Each one is also saved in the workspace, so it can be read again or sent as a file, such as an attachment with ConnectorAttach:";

#[derive(Debug, Default)]
pub struct Kept {
    pub images: Vec<Image>,
    pub note: Option<String>,
}

pub fn keep(files: &dyn Files, root: &str, stamp: i64, pictures: Vec<Picture>) -> Kept {
    if pictures.is_empty() {
        return Kept::default();
    }
    let root = root.trim_end_matches('/');
    let home = toolbox::brand::folder();
    keep_out_of_git(files, root);
    let mut lines = vec![NOTE.to_string()];
    let mut images = Vec::new();
    for (at, picture) in pictures.into_iter().enumerate() {
        let number = at + 1;
        let path = format!(
            "{home}/pasted/{stamp}-{number}.{}",
            extension(&picture.media_type)
        );
        lines.push(
            match files.write_bytes(&format!("{root}/{path}"), &picture.bytes) {
                Ok(()) => format!("- image {number}: {path}"),
                Err(why) => format!("- image {number}: not saved, {why}"),
            },
        );
        images.push(Image {
            data: encoding::base64::encode(&picture.bytes),
            media_type: picture.media_type,
        });
    }
    Kept {
        images,
        note: Some(lines.join("\n")),
    }
}

fn extension(media_type: &str) -> &str {
    match media_type {
        "image/jpeg" => "jpg",
        other => other.strip_prefix("image/").unwrap_or("bin"),
    }
}

#[cfg(test)]
mod tests;
