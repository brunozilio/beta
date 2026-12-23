use super::Shelf;
use crate::testing::Scratch;

const CALL: &str = "{\"model\":\"a:m\",\"at\":1000,\"input\":5}\n";

fn tokens(shelf: &Shelf, folder: &Scratch) -> (usize, f64, bool) {
    shelf.read(&folder.0.join("sessions"), |held| {
        let sums = held.all().flat_map(|(_, session)| session.used.values());
        (
            held.all().count(),
            sums.map(|sum| sum.tokens).sum(),
            held.whole(),
        )
    })
}

#[test]
fn only_what_was_added_is_read_again_and_a_line_half_written_waits() {
    let folder = Scratch::new("shelf");
    let shelf = Shelf::default();
    assert_eq!(tokens(&shelf, &folder), (0, 0.0, true));
    folder.write("sessions/1-a.usage", &format!("{CALL}{{\"model\":\"a"));
    folder.write("sessions/1-a.jsonl", CALL);
    assert_eq!(tokens(&shelf, &folder), (1, 5.0, true));
    assert_eq!(tokens(&shelf, &folder), (1, 5.0, true));
    folder.write("sessions/1-a.usage", &format!("{CALL}{CALL}"));
    assert_eq!(tokens(&shelf, &folder), (1, 10.0, true));
    folder.write("sessions/1-a.usage", CALL);
    assert_eq!(tokens(&shelf, &folder), (1, 5.0, true));
    std::fs::remove_file(folder.0.join("sessions/1-a.usage")).unwrap();
    assert_eq!(tokens(&shelf, &folder), (0, 0.0, true));
}

#[test]
fn a_reading_has_a_limit_says_it_is_not_whole_and_goes_on_at_the_next_one() {
    let folder = Scratch::new("shelf-limit");
    for id in ["1-a", "2-b", "3-c"] {
        folder.write(&format!("sessions/{id}.usage"), CALL);
    }
    let shelf = Shelf::of(CALL.len() as u64 * 2);
    assert_eq!(tokens(&shelf, &folder), (2, 10.0, false));
    assert_eq!(tokens(&shelf, &folder), (3, 15.0, true));
}
