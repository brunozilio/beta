use super::*;

const SECRET: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

fn keys() -> Keys {
    Keys {
        control: control(SECRET),
        proving: proving(SECRET),
    }
}

#[test]
fn the_key_that_commands_the_daemon_is_made_from_the_secret_and_is_not_what_it_proves_with() {
    let key = control(SECRET);
    assert!(key.len() == 64 && key != SECRET);
    assert_ne!(key, proving(SECRET));
    assert_ne!(key, control(&SECRET.replace('0', "1")));
}

#[test]
fn a_proof_opens_only_a_known_message_with_its_own_nonces() {
    let made = signed(&control(SECRET), CLIENT_SIDE, &["a", "b"]);
    for kind in KINDS {
        assert!(keys().proves(kind, &made, &["a", "b"]), "{kind}");
    }
    assert!(!keys().proves("ping", &made, &["b", "a"]));
    for kind in ["register", "view", "phone", "anything", ""] {
        assert!(!keys().proves(kind, &made, &["a", "b"]), "{kind}");
    }
}

#[test]
fn the_secret_itself_its_key_and_an_empty_proof_open_nothing() {
    let wrong = signed(SECRET, CLIENT_SIDE, &["a", "b"]);
    let other = signed(&control(SECRET), DAEMON_SIDE, &["a", "b"]);
    for given in [SECRET, &control(SECRET), "", &wrong, &other] {
        assert!(!keys().proves("stop", given, &["a", "b"]));
    }
}
