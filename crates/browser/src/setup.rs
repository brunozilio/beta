use std::env;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

const PAGE: &str = "chrome://extensions";
const KNOWN: [(&str, &str, &str); 7] = [
    ("Google Chrome", "com.google.Chrome", "google-chrome"),
    ("Dia", "company.thebrowser.dia", ""),
    ("Arc", "company.thebrowser.Browser", ""),
    ("Microsoft Edge", "com.microsoft.edgemac", "microsoft-edge"),
    ("Brave Browser", "com.brave.Browser", "brave-browser"),
    ("Chromium", "org.chromium.Chromium", "chromium"),
    ("Vivaldi", "com.vivaldi.Vivaldi", "vivaldi"),
];
const SCHEME: &str = "LSHandlerURLScheme = https;";
const ROLE: &str = "LSHandlerRoleAll = ";
const CLIPBOARDS: [&[&str]; 3] = [
    &["pbcopy"],
    &["wl-copy"],
    &["xclip", "-selection", "clipboard"],
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chromium {
    pub name: &'static str,
    pub default: bool,
    bundle: &'static str,
    binary: &'static str,
}

fn said(program: &str, args: &[&str]) -> String {
    let output = Command::new(program).args(args).output();
    output.map_or(String::new(), |output| {
        String::from_utf8_lossy(&output.stdout).into_owned()
    })
}

pub fn default_bundle(handlers: &str) -> Option<String> {
    let before = &handlers[..handlers.find(SCHEME)?];
    let role = &before[before.rfind(ROLE)? + ROLE.len()..];
    let bundle = role.split(';').next()?.trim().trim_matches('"');
    Some(bundle.to_lowercase())
}

fn on_path(binary: &str) -> bool {
    let path = env::var("PATH").unwrap_or_default();
    !binary.is_empty()
        && path
            .split(':')
            .any(|folder| Path::new(folder).join(binary).is_file())
}

fn on_mac() -> Vec<Chromium> {
    let handlers = said(
        "defaults",
        &[
            "read",
            "com.apple.LaunchServices/com.apple.launchservices.secure",
            "LSHandlers",
        ],
    );
    let default = default_bundle(&handlers).unwrap_or_default();
    let home = env::var("HOME").unwrap_or_default();
    let here = |name: &str| {
        let app = format!("Applications/{name}.app");
        Path::new("/").join(&app).is_dir() || Path::new(&home).join(&app).is_dir()
    };
    let known = KNOWN.iter().filter(|(name, _, _)| here(name));
    known
        .map(|&(name, bundle, binary)| Chromium {
            name,
            default: bundle.to_lowercase() == default,
            bundle,
            binary,
        })
        .collect()
}

fn on_linux() -> Vec<Chromium> {
    let default = said("xdg-settings", &["get", "default-web-browser"]);
    let known = KNOWN.iter().filter(|(_, _, binary)| on_path(binary));
    known
        .map(|&(name, bundle, binary)| Chromium {
            name,
            default: default.starts_with(binary),
            bundle,
            binary,
        })
        .collect()
}

pub fn ordered(mut found: Vec<Chromium>) -> Vec<Chromium> {
    found.sort_by_key(|each| !each.default);
    found
}

pub fn installed() -> Vec<Chromium> {
    ordered(match env::consts::OS {
        "macos" => on_mac(),
        "linux" => on_linux(),
        _ => Vec::new(),
    })
}

pub fn open_extensions(chromium: &Chromium) -> Result<(), String> {
    let mut command = match env::consts::OS {
        "macos" => {
            let mut command = Command::new("open");
            command.args(["-b", chromium.bundle, PAGE]);
            command
        }
        _ => {
            let mut command = Command::new(chromium.binary);
            command.arg(PAGE);
            command
        }
    };
    let quiet = command.stdout(Stdio::null()).stderr(Stdio::null());
    let started = quiet.spawn().map(|_| ());
    started.map_err(|error| {
        format!(
            "{} did not open ({error}); open {PAGE} in it yourself",
            chromium.name
        )
    })
}

fn piped(command: &[&str], text: &str) -> bool {
    let Some((program, args)) = command.split_first() else {
        return false;
    };
    let mut command = Command::new(program);
    let quiet = command
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null());
    let Ok(mut child) = quiet.stderr(Stdio::null()).spawn() else {
        return false;
    };
    let wrote = child
        .stdin
        .take()
        .is_some_and(|mut input| input.write_all(text.as_bytes()).is_ok());
    wrote && child.wait().is_ok_and(|status| status.success())
}

pub fn copy(text: &str) -> bool {
    CLIPBOARDS.iter().any(|command| piped(command, text))
}

#[cfg(test)]
mod tests {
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
}
