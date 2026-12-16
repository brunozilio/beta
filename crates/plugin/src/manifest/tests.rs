use super::{Manifest, read};

#[test]
fn a_manifest_names_the_plugin_and_the_program_in_its_folder() {
    let source = "name = \"providers\"\nversion = \"1.2.0\"\ndescription = \"More AI providers\"\ncommand = \"demo-providers\"\n";
    assert_eq!(
        read(source),
        Ok(Manifest {
            name: "providers".into(),
            version: "1.2.0".into(),
            description: "More AI providers".into(),
            command: "demo-providers".into(),
            page: None,
        })
    );
}

#[test]
fn a_command_outside_the_plugin_folder_is_refused() {
    for command in ["../bin/sh", "/bin/sh", "sub/run", ".hidden", "a b"] {
        let source = format!(
            "name = \"x\"\nversion = \"1\"\ndescription = \"d\"\ncommand = \"{command}\"\n"
        );
        assert!(read(&source).is_err(), "{command}");
    }
}

#[test]
fn a_name_that_is_not_a_plain_word_is_refused() {
    for name in [
        "Big",
        "1st",
        "a_b",
        "a-",
        "",
        "averyveryveryveryverylongpluginname",
    ] {
        let source =
            format!("name = \"{name}\"\nversion = \"1\"\ndescription = \"d\"\ncommand = \"run\"\n");
        assert!(read(&source).is_err(), "{name}");
    }
}

#[test]
fn a_missing_field_is_named() {
    let refused = read("name = \"x\"\ncommand = \"run\"\n").unwrap_err();
    assert!(refused.contains("version"), "{refused}");
}

#[test]
fn a_manifest_may_name_the_program_that_serves_its_page() {
    let source = "name = \"flow\"\nversion = \"1\"\ndescription = \"d\"\ncommand = \"flow\"\npage = \"board\"\n";
    assert_eq!(
        read(source).map(|manifest| manifest.page),
        Ok(Some("board".into()))
    );
}

#[test]
fn a_page_outside_the_plugin_folder_is_refused() {
    for page in ["../board", "/bin/sh", "sub/board", ".board", "a b"] {
        let source = format!(
            "name = \"x\"\nversion = \"1\"\ndescription = \"d\"\ncommand = \"run\"\npage = \"{page}\"\n"
        );
        assert!(read(&source).is_err(), "{page}");
    }
}
