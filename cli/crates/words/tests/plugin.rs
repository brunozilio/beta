use words::{add, choose, translate};

#[test]
fn a_plugin_brings_its_own_texts_and_never_replaces_the_program_s() {
    add(
        "Italian",
        "Plugin hello\tCiao dal plugin\nCancel\tsovrascritto\n",
    )
    .unwrap();
    assert!(add("Klingon", "a\tb\n").is_err());
    choose("Italian");
    assert_eq!(translate("Plugin hello"), "Ciao dal plugin");
    assert_ne!(translate("Cancel"), "sovrascritto");
    assert!(add("Italian", "late\ttardi\n").is_err());
}
