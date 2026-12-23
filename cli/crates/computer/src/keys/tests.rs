use super::{Modifier, chord, modifiers};

#[test]
fn a_chord_splits_into_what_is_held_and_the_key() {
    let saved = chord("ctrl+shift+s").unwrap();
    assert_eq!(saved.held, [Modifier::Ctrl, Modifier::Shift]);
    assert_eq!(saved.key, "s");
    assert_eq!(chord("Return").unwrap().key, "Return");
    assert_eq!(chord("ctrl++").unwrap().key, "+");
    assert_eq!(chord("+").unwrap().key, "+");
    assert!(chord("").is_err());
    assert!(chord("hyper+a").is_err());
    assert_eq!(modifiers("cmd").unwrap(), [Modifier::Super]);
}

#[test]
fn keys_that_leave_the_application_are_system_keys() {
    for each in [
        "cmd+q",
        "alt+Tab",
        "ctrl+alt+Delete",
        "ctrl+alt+F2",
        "super+l",
        "ctrl+alt+esc",
        "super+ ",
        "cmd+alt+escape",
        "super",
        "shift+cmd",
    ] {
        assert!(chord(each).unwrap().system(), "{each}");
    }
    for each in [
        "ctrl+s",
        "cmd+a",
        "Tab",
        "F4",
        "ctrl+alt+a",
        "shift",
        "ctrl",
    ] {
        assert!(!chord(each).unwrap().system(), "{each}");
    }
}
