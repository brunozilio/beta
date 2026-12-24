use super::{Errand, last};
use crate::spec::tests::spec;
use crate::testing::{Folder, task};

#[test]
fn a_command_whose_worker_is_gone_fails_and_the_next_one_sends_everything_again() {
    let folder = Folder::new("errand");
    let errand = Errand {
        home: folder.0.join("home"),
        worker: "w".to_string(),
        name: "Mac".to_string(),
        root: task(&folder),
        brought: Vec::new(),
        spec: spec(),
    };
    let kept = folder.write("home/board/placed/t-1.w", "g 0\n");
    assert_eq!(errand.run(), 1);
    assert!(!kept.exists());
}

#[test]
fn a_failure_says_the_last_line_the_worker_printed() {
    assert_eq!(last(b"one\ntar: no space left\n\n"), "tar: no space left");
    assert_eq!(last(b""), "it said nothing");
}
