use super::{MUTE, Place, Voice};

#[test]
fn each_place_turns_to_the_other_and_back() {
    for place in [Place::Here, Place::Server] {
        assert_ne!(place.other(), place);
        assert_eq!(place.other().other(), place);
        assert_eq!(Place::from_key(place.key()), place);
    }
}

#[test]
fn an_unknown_place_means_this_computer() {
    assert_eq!(Place::from_key("moon"), Place::Here);
}

#[test]
fn a_program_without_sound_never_listens() {
    assert!(!MUTE.on());
    let chosen = super::Chosen {
        name: "pm_santa".to_string(),
        runs: Place::Here,
    };
    assert!(MUTE.start(&chosen).is_err());
}
