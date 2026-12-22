use super::Printed;

#[test]
fn a_piece_starts_where_it_was_asked_and_never_cuts_a_letter() {
    let log = "é1é2".as_bytes();
    let all = Printed::of(log, 10, None);
    assert_eq!((all.first, all.from, all.end), (10, 10, 16));
    assert_eq!(all.text, "é1é2");
    assert_eq!(Printed::of(log, 10, Some(13)).text, "é2");
    assert_eq!(Printed::of(log, 10, Some(3)).from, 10);
    let end = Printed::of(log, 10, Some(99));
    assert_eq!((end.from, end.end, end.text.as_str()), (16, 16, ""));
    let half = Printed::of(&log[..4], 0, None);
    assert_eq!((half.end, half.text.as_str()), (3, "é1"));
}

#[test]
fn a_long_log_gives_its_last_piece_first() {
    let log = "é".repeat(Printed::MOST);
    let last = Printed::of(log.as_bytes(), 1, None);
    assert_eq!(last.text.len(), Printed::MOST);
    assert_eq!(last.end, 1 + log.len() as u64);
    let odd = format!("a{log}");
    let last = Printed::of(odd.as_bytes(), 0, None);
    assert!(last.text.chars().all(|letter| letter == 'é'));
}
