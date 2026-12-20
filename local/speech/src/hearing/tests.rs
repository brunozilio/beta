use super::encoder::{Encoder, places};
use super::special;

#[test]
fn marks_that_are_not_words_are_left_out() {
    assert!(special("<|pt|>"));
    assert!(special("<unk>"));
    assert!(!special("\u{2581}casa"));
}

#[test]
fn the_middle_place_is_where_a_frame_sees_itself() {
    let found = places(3);
    let middle = &found[2 * 1024..3 * 1024];
    assert!(
        middle
            .chunks(2)
            .all(|pair| pair[0] == 0.0 && pair[1] == 1.0)
    );
}

#[test]
fn eight_feature_frames_shrink_to_one() {
    assert_eq!(Encoder::frames(881), 111);
    assert_eq!(Encoder::frames(8), 1);
}
