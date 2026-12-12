use super::*;

#[test]
fn columns_count_characters_while_the_server_counts_utf16_units() {
    let line = "let 🙂 = ação;";
    assert_eq!(units(line, 1), 0);
    assert_eq!(units(line, 7), 7);
    assert_eq!(column(line, 7), 7);
    assert_eq!(column(line, 0), 1);
    assert_eq!(column("ab", 5), 6);
}

#[test]
fn a_point_is_read_from_and_written_as_line_and_character() {
    let point = Point { line: 4, units: 2 };
    assert_eq!(Point::of(&point.json()), Some(point));
    assert_eq!(Point::of(&json::parse("{}").unwrap()), None);
}
