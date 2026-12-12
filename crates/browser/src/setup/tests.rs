use super::*;

const HANDLERS: &str = r#"(
        {
        LSHandlerPreferredVersions =         {
            LSHandlerRoleAll = "-";
        };
        LSHandlerRoleAll = "com.apple.mail";
        LSHandlerURLScheme = mailto;
    },
        {
        LSHandlerPreferredVersions =         {
            LSHandlerRoleAll = "-";
        };
        LSHandlerRoleAll = "company.thebrowser.dia";
        LSHandlerURLScheme = https;
    }
)"#;

fn chromium(name: &'static str, default: bool) -> Chromium {
    Chromium {
        name,
        default,
        bundle: "",
        binary: "",
    }
}

#[test]
fn the_default_browser_is_the_handler_of_https_and_none_when_it_is_not_listed() {
    assert_eq!(
        default_bundle(HANDLERS),
        Some("company.thebrowser.dia".to_string())
    );
    assert_eq!(default_bundle("()"), None);
    assert_eq!(default_bundle(""), None);
}

#[test]
fn the_default_browser_comes_first_and_the_others_keep_their_order() {
    let found = vec![
        chromium("Google Chrome", false),
        chromium("Dia", true),
        chromium("Arc", false),
    ];
    let names: Vec<&str> = ordered(found).iter().map(|each| each.name).collect();
    assert_eq!(names, ["Dia", "Google Chrome", "Arc"]);
}

#[test]
fn a_browser_that_is_not_installed_says_to_open_the_page_by_hand() {
    let missing = Chromium {
        name: "Nowhere",
        default: false,
        bundle: "none.such.bundle",
        binary: "no-such-browser-binary",
    };
    if env::consts::OS != "macos" {
        let error = open_extensions(&missing).unwrap_err();
        assert!(error.contains("chrome://extensions"));
    }
    assert!(!on_path("no-such-browser-binary") && !on_path(""));
}
