use super::{counts, duration, median, rate, rows};

#[test]
fn rows_line_up_their_values() {
    let lines = rows(&[
        ("a".to_string(), "1".to_string()),
        ("longer".to_string(), "2".to_string()),
    ]);
    assert_eq!(lines, vec!["a        1", "longer   2"]);
}

#[test]
fn figures_read_the_same_way_everywhere() {
    assert_eq!(rate(1, 4), "25.0%  (1/4)");
    assert_eq!(rate(1, 0), "—");
    assert_eq!(rate(9_314_969, 10_533_800), "88.4%  (9.3m/10.5m)");
    assert_eq!(duration(4_200), "4.2s");
    assert_eq!(duration(125_000), "2m 5s");
    assert_eq!(duration(7_380_000), "2h 3m");
    assert_eq!(median(&[5, 1, 3]), Some(3));
    assert_eq!(median(&[4, 1, 3, 2]), Some(2));
    assert_eq!(median(&[]), None);
    let named = [("Bash".to_string(), 9), ("Grep".to_string(), 2)];
    assert_eq!(counts(&named, 1), "Bash 9");
}
