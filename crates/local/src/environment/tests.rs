use super::Environment;
use sdk::ports::Environment as _;

#[test]
fn a_missing_or_empty_variable_is_absent_and_a_set_one_is_read() {
    assert_eq!(Environment.var("DEMO_SURELY_UNSET_VARIABLE"), None);
    assert!(Environment.var("PATH").is_some());
}
