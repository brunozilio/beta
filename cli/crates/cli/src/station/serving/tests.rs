use super::{chromium, told, waited};
use std::path::Path;
use std::time::Duration;

#[test]
fn a_station_that_never_comes_up_ends_instead_of_serving() {
    let failed = waited("screen", Duration::ZERO, &|| false);
    assert!(failed.unwrap_err().contains("screen"));
    assert!(waited("screen", Duration::ZERO, &|| true).is_ok());
}

#[test]
fn a_problem_is_told_as_a_failed_answer() {
    assert_eq!(browser::output(&told("no")), Err("no".to_string()));
}

#[test]
fn the_browser_loads_the_extension_in_a_profile_of_its_own() {
    let line = chromium(Path::new("/h"), Path::new("/h/browser/extension")).join(" ");
    assert!(line.contains("--user-data-dir=/h/profile"));
    assert!(line.contains("--load-extension=/h/browser/extension"));
}
