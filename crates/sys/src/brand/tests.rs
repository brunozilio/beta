use super::*;

#[test]
fn reads_the_name_from_its_own_line() {
    assert_eq!(value("name = \"acme\"\n", KEY), "acme");
    assert_eq!(value("title = \"x\"\nname = \"acme-2\"\n", KEY), "acme-2");
    assert_eq!(value("surname = \"acme\"\n", KEY), "");
    assert_eq!(value("", KEY), "");
    let both = "name = \"acme\"\ncoauthor = \"Acme <bot@acme.dev>\"\n";
    assert_eq!(value(both, COAUTHOR_KEY), "Acme <bot@acme.dev>");
}

#[test]
fn takes_only_a_name_that_fits_a_folder_a_variable_and_a_link() {
    assert!(valid(b"acme"));
    assert!(valid(b"acme-2"));
    for wrong in ["", "Acme", "2acme", "ac me", "acme.", "acme/x", "-acme"] {
        assert!(!valid(wrong.as_bytes()), "{wrong}");
    }
    assert!(!valid("a".repeat(LONGEST + 1).as_bytes()));
}

#[test]
fn takes_only_a_coauthor_that_is_a_name_and_an_email() {
    for right in ["Beta <beta@agent.invalid>", "Acme Bot <bot@acme.dev>"] {
        assert!(signature(right.as_bytes()), "{right}");
    }
    let wrong = [
        "",
        "Beta",
        "<beta@x.io>",
        "Beta<beta@x.io>",
        "Beta <beta>",
        "Beta <beta@x.io> more",
        "It's <a@b.io>",
        "Beta <a@b.io>>",
        "Beta <a@b.io$(rm)>",
    ];
    for each in wrong {
        assert!(!signature(each.as_bytes()), "{each}");
    }
    assert!(!signature(
        format!("{} <a@b.io>", "a".repeat(SIGNATURE)).as_bytes()
    ));
}

#[test]
fn the_brand_file_names_a_valid_brand() {
    assert!(valid(name().as_bytes()));
    assert_eq!(home(), format!(".{}", name()));
    assert_eq!(folder(), ".agents");
    assert!(title().to_lowercase() == name());
    assert_eq!(trailer(), format!("Co-authored-by: {}", coauthor()));
    assert!(coauthor().ends_with(&format!("<{}>", email())));
}

#[test]
fn makes_the_variables_and_fills_a_text_from_the_name() {
    let upper = name().to_ascii_uppercase().replace('-', "_");
    assert_eq!(variable("HOME"), format!("{upper}_HOME"));
    assert_eq!(
        fill("{folder}/worktrees and {name}.task.id"),
        format!("{}/worktrees and {}.task.id", folder(), name())
    );
    static KEPT: OnceLock<String> = OnceLock::new();
    assert_eq!(filled(&KEPT, "{folder}"), folder());
    assert_eq!(filled(&KEPT, "ignored once filled"), folder());
}
