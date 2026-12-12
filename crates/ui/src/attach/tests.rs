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
