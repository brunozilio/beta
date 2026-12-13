use super::*;

#[test]
fn long_runs_and_lopsided_codes_cost_more() {
    assert_eq!(runs(&[true; 5]), 3);
    assert_eq!(runs(&[true, false, true, false]), 0);
    assert_eq!(balance(&[true, false]), 0);
    assert!(balance(&[true; 10]) > 0);
}
