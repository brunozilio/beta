use super::keep;
use crate::console::Picture;
use builtin::hooks::guardrails::IGNORED;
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
            .read(&toolbox::brand::fill("/work/{folder}/pasted/1700-1.png"))
            .unwrap(),
        "one"
    );
    assert_eq!(
        files
            .read(&toolbox::brand::fill("/work/{folder}/pasted/1700-2.jpg"))
            .unwrap(),
        "two"
    );
    assert_eq!(
        files
            .read(&toolbox::brand::fill("/work/{folder}/.gitignore"))
            .unwrap(),
        IGNORED
    );
    let note = kept.note.unwrap();
    assert!(note.contains("ConnectorAttach"));
    assert!(note.ends_with(&toolbox::brand::fill(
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
    assert!(!files.exists(&toolbox::brand::fill("/work/{folder}/.gitignore")));
}

#[test]
fn an_ignore_file_that_hides_everything_is_replaced_and_one_of_the_team_is_kept() {
    let files = Memory::default();
    files
        .write(&toolbox::brand::fill("/work/{folder}/.gitignore"), "*\n")
        .unwrap();
    keep(&files, "/work", 1, vec![picture("image/png", b"one")]);
    assert_eq!(
        files
            .read(&toolbox::brand::fill("/work/{folder}/.gitignore"))
            .unwrap(),
        IGNORED
    );
    files
        .write(
            &toolbox::brand::fill("/work/{folder}/.gitignore"),
            "/*\n!/hooks\n",
        )
        .unwrap();
    keep(&files, "/work", 2, vec![picture("image/png", b"two")]);
    assert_eq!(
        files
            .read(&toolbox::brand::fill("/work/{folder}/.gitignore"))
            .unwrap(),
        "/*\n!/hooks\n"
    );
}
