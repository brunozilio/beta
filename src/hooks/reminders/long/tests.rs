use super::Long;
use crate::hooks::reminders::testing::Bed;
use sdk::Reminder;

#[test]
fn a_long_session_gets_the_check_every_forty_messages() {
    let bed = Bed::default();
    let long = Long::default();
    let checks = (0..80)
        .filter_map(|_| long.message(&bed.ctx(), false))
        .count();
    assert_eq!(checks, 2);
    long.begin();
    assert!((0..39).all(|_| long.message(&bed.ctx(), false).is_none()));
}
