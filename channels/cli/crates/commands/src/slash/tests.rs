use super::glanced;
use crate::views::status::{CONTEXT, STATUS, USAGE};

#[test]
fn only_the_commands_of_the_status_panel_open_over_a_turn_each_on_its_tab() {
    assert_eq!(glanced("/usage"), Some(USAGE));
    assert_eq!(glanced("/status"), Some(STATUS));
    assert_eq!(glanced(" /context "), Some(CONTEXT));
    assert_eq!(glanced("/clear"), None);
    assert_eq!(glanced("/compact"), None);
    assert_eq!(glanced("usage"), None);
    assert_eq!(glanced("/nothing"), None);
}
