use super::capped;

#[test]
fn a_long_result_keeps_its_start_and_end_with_a_note() {
    let long = format!("{}end", "é".repeat(70_000));
    let cut = capped(&long);
    assert!(cut.chars().count() < 60_000 && cut.contains("left out here"));
    assert!(cut.contains("end\n... only the first and last lines were kept"));
}
