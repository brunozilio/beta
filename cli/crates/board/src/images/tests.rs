use super::{forget, keep, media, read, sent};
use crate::testing::{Scratch, parsed};
use encoding::base64::encode;
use json::Value;
use std::os::unix::fs::PermissionsExt;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nrest";

fn given(images: &[&[u8]]) -> Value {
    let each: Vec<String> = images
        .iter()
        .map(|bytes| format!("\"{}\"", encode(bytes)))
        .collect();
    parsed(&format!(r#"{{"images":[{}]}}"#, each.join(",")))
}

#[test]
fn only_a_few_small_images_are_taken_and_by_what_they_hold() {
    assert_eq!(read(&given(&[PNG])), Ok(vec![PNG.to_vec()]));
    assert_eq!(read(&parsed("{}")), Ok(Vec::new()));
    let wrong = read(&given(&[b"<svg onload=x>"])).unwrap_err();
    assert_eq!(wrong, "send a PNG, JPEG, GIF or WebP image");
    assert!(read(&given(&[PNG; 6])).is_err());
    let mut large = PNG.to_vec();
    large.resize(super::LARGEST + 1, 0);
    assert!(read(&given(&[&large])).unwrap_err().contains("over 5 MB"));
    assert_eq!(media("a.svg"), "application/octet-stream");
}

#[test]
fn an_image_is_kept_for_its_task_alone_and_goes_with_it() {
    let data = Scratch::new("images");
    let names = keep((&data.0, "t"), &testkit::Fixed, &[PNG.to_vec()]).unwrap();
    let file = data.0.join("images/t").join(&names[0]);
    let mode = file.metadata().unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    let told = sent((&data.0, "t"), &names).unwrap();
    assert_eq!(told[0].get("type").unwrap().as_str(), Some("image/png"));
    assert!(sent((&data.0, "other"), &names).is_err());
    forget(&data.0, "t");
    assert!(!file.exists());
}

const MP4: &[u8] = b"\0\0\0\x18ftypisomrest";
const WEBM: &[u8] = b"\x1a\x45\xdf\xa3\x42\x82\x84webmrest";

#[test]
fn a_recording_is_a_capture_up_to_25_mb_and_never_an_image_of_a_message() {
    for (bytes, kind) in [(MP4, "video/mp4"), (WEBM, "video/webm")] {
        assert!(super::capture(bytes.to_vec()).is_ok());
        assert!(read(&given(&[bytes])).is_err());
        let data = Scratch::new("images");
        let names = keep((&data.0, "t"), &testkit::Fixed, &[bytes.to_vec()]).unwrap();
        assert_eq!(media(&names[0]), kind);
    }
    let still = b"\0\0\0\x18ftypheicrest".to_vec();
    assert!(super::capture(still).is_err());
    let matroska = b"\x1a\x45\xdf\xa3\x42\x82\x88matroska".to_vec();
    assert!(super::capture(matroska).is_err());
    let mut long = MP4.to_vec();
    long.resize(super::LONGEST + 1, 0);
    assert!(super::capture(long).unwrap_err().contains("over 25 MB"));
}
