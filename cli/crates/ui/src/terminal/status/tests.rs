use super::spinner_frame;
use std::time::Duration;

#[test]
fn spinner_advances_every_frame() {
    assert_eq!(spinner_frame(Duration::from_millis(0)), "·");
    assert_eq!(spinner_frame(Duration::from_millis(130)), "✢");
    assert_eq!(spinner_frame(Duration::from_millis(1200)), "·");
}
