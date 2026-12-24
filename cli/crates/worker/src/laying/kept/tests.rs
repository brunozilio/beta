use super::{Kept, Shelf};
use crate::laying::{Listed, Meta};
use crate::testing::Folder;

#[test]
fn what_the_worker_has_is_kept_between_commands_and_forgotten_when_it_is_lost() {
    let folder = Folder::new("kept");
    let file = folder.0.join("placed/t.w");
    let shelf = Shelf::open(&file).unwrap();
    assert_eq!(shelf.read(), Kept::default());
    let meta = Meta {
        mode: 33188,
        size: 4,
        at: 1_798_000_000_123_456_789,
    };
    let kept = Kept {
        generation: "g1".to_string(),
        brought: true,
        files: Listed::from([("/a b|c".to_string(), meta)]),
    };
    shelf.write(&kept).unwrap();
    assert_eq!(shelf.read(), kept);
    shelf.forget();
    assert_eq!(shelf.read(), Kept::default());
}
