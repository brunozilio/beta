use super::{HEARING, LEAD, Model, NAMES, SPEAKING, Wanted, download, ready};
use std::cell::Cell;
use std::fs;
use std::path::{Path, PathBuf};

const FILE: [Wanted; 1] = [Wanted {
    path: "voices/one.bin",
    bytes: 3,
    sum: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
}];

const ONE: Model = Model {
    shelf: "voices",
    folder: "one",
    place: "https://example.invalid/one",
    files: &FILE,
};

fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("voice-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    folder
}

#[test]
fn every_voice_offered_is_downloaded() {
    assert!(NAMES.contains(&LEAD));
    for name in NAMES {
        let path = format!("voices/{name}.safetensors");
        assert!(
            SPEAKING.files.iter().any(|wanted| wanted.path == path),
            "{name}"
        );
    }
}

#[test]
fn a_file_is_brought_once() {
    let (folder, times) = (scratch("once"), Cell::new(0));
    let fetch = |url: &str, to: &Path, _: u64| {
        assert!(url.ends_with("/voices/one.bin"));
        times.set(times.get() + 1);
        fs::write(to, "abc").map_err(|error| error.to_string())
    };
    assert!(!ready(&folder, &FILE));
    download(&folder, &ONE, &fetch).unwrap();
    download(&folder, &ONE, &fetch).unwrap();
    assert!(ready(&folder, &FILE));
    assert_eq!(times.get(), 1);
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_file_that_does_not_match_is_thrown_away() {
    let folder = scratch("other");
    let fetch =
        |_: &str, to: &Path, _: u64| fs::write(to, "abd").map_err(|error| error.to_string());
    assert!(download(&folder, &ONE, &fetch).is_err());
    assert!(!ready(&folder, &FILE));
    assert_eq!(fs::read_dir(folder.join("voices")).unwrap().count(), 0);
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn speaking_and_hearing_keep_to_folders_of_their_own() {
    assert_ne!(SPEAKING.folder, HEARING.folder);
    for model in [SPEAKING, HEARING] {
        assert!(model.place.starts_with("https://huggingface.co/"));
        assert!(model.files.iter().all(|wanted| wanted.sum.len() == 64));
    }
}
