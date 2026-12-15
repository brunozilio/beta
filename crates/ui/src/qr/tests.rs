use super::*;

#[test]
fn two_rows_of_modules_share_one_line_inside_a_quiet_zone() {
    let shown = lines("demo").unwrap();
    assert_eq!(shown.len(), 13);
    assert!(shown.iter().all(|line| line.matches('▀').count() == 25));
    assert!(shown[0].starts_with(&format!("\u{1b}[38;5;{LIGHT};48;5;{LIGHT}m")));
}
