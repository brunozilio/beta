use crate::console::Picture;
use builtin::hooks::guardrails::IGNORED;
use sdk::Image;
use sdk::ports::Files;

const NOTE: &str = "The person pasted images into this message. Each one is also saved in the workspace, so it can be read again or sent as a file, such as an attachment with connector_attach:";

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
    let home = sys::brand::folder();
    let ignore = format!("{root}/{home}/.gitignore");
    let stale = files.read(&ignore).is_ok_and(|text| text.trim() == "*");
    if stale || !files.exists(&ignore) {
        let _ = files.write(&ignore, IGNORED);
    }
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
mod tests {
    use super::{IGNORED, keep};
    use crate::console::Picture;
    use sdk::ports::Files;
    use testkit::Memory;

    fn picture(media_type: &str, bytes: &[u8]) -> Picture {
        Picture {
            media_type: media_type.to_string(),
            bytes: bytes.to_vec(),
        }
    }

    #[test]
    fn pasted_images_are_saved_in_the_workspace_out_of_git_and_named_to_the_model() {
        let files = Memory::default();
        let pictures = vec![picture("image/png", b"one"), picture("image/jpeg", b"two")];
        let kept = keep(&files, "/work/", 1700, pictures);
        assert_eq!(
            files
                .read(&sys::brand::fill("/work/{folder}/pasted/1700-1.png"))
                .unwrap(),
            "one"
        );
        assert_eq!(
            files
                .read(&sys::brand::fill("/work/{folder}/pasted/1700-2.jpg"))
                .unwrap(),
            "two"
        );
        assert_eq!(
            files
                .read(&sys::brand::fill("/work/{folder}/.gitignore"))
                .unwrap(),
            IGNORED
        );
        let note = kept.note.unwrap();
        assert!(note.contains("connector_attach"));
        assert!(note.ends_with(&sys::brand::fill(
            "- image 1: {folder}/pasted/1700-1.png\n- image 2: {folder}/pasted/1700-2.jpg"
        )));
        assert_eq!(kept.images.len(), 2);
        assert_eq!(kept.images[0].data, "b25l");
        assert_eq!(kept.images[1].media_type, "image/jpeg");
    }

    #[test]
    fn nothing_is_written_or_said_without_images() {
        let files = Memory::default();
        let kept = keep(&files, "/work", 1, Vec::new());
        assert!(kept.note.is_none() && kept.images.is_empty());
        assert!(!files.exists(&sys::brand::fill("/work/{folder}/.gitignore")));
    }

    #[test]
    fn an_ignore_file_that_hides_everything_is_replaced_and_one_of_the_team_is_kept() {
        let files = Memory::default();
        files
            .write(&sys::brand::fill("/work/{folder}/.gitignore"), "*\n")
            .unwrap();
        keep(&files, "/work", 1, vec![picture("image/png", b"one")]);
        assert_eq!(
            files
                .read(&sys::brand::fill("/work/{folder}/.gitignore"))
                .unwrap(),
            IGNORED
        );
        files
            .write(
                &sys::brand::fill("/work/{folder}/.gitignore"),
                "/*\n!/hooks\n",
            )
            .unwrap();
        keep(&files, "/work", 2, vec![picture("image/png", b"two")]);
        assert_eq!(
            files
                .read(&sys::brand::fill("/work/{folder}/.gitignore"))
                .unwrap(),
            "/*\n!/hooks\n"
        );
    }
}
