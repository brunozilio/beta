use super::{Asked, asked, told};
use commands::{Plugged, Plugins};

fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_string).collect()
}

#[test]
fn the_plugins_subcommand_lists_installs_updates_and_removes() {
    assert_eq!(asked(&words("plugins")), Ok(Some(Asked::List)));
    assert_eq!(asked(&words("plugins list")), Ok(Some(Asked::List)));
    assert_eq!(
        asked(&words(
            "plugins install brunozilio/beta-provider-claude@v0.1.2"
        )),
        Ok(Some(Asked::Install(
            "brunozilio/beta-provider-claude@v0.1.2".into()
        )))
    );
    assert_eq!(
        asked(&words("plugins update flow")),
        Ok(Some(Asked::Update("flow".into())))
    );
    assert_eq!(
        asked(&words("plugins remove flow")),
        Ok(Some(Asked::Remove("flow".into())))
    );
    assert_eq!(asked(&words("-p plugins")), Ok(None));
    for wrong in ["plugins install", "plugins add x", "plugins install a b"] {
        assert!(
            asked(&words(wrong))
                .unwrap_err()
                .contains("plugins install <owner/repo>"),
            "{wrong}"
        );
    }
}

struct Shelved;

impl Plugins for Shelved {
    fn installed(&self) -> Vec<Plugged> {
        vec![Plugged {
            name: "flow".into(),
            version: "0.2.0".into(),
            description: "The flow".into(),
            offers: vec!["2 skills".into(), "1 hook".into()],
            ..Plugged::default()
        }]
    }

    fn install(&self, from: &str) -> Result<Plugged, String> {
        match from {
            "o/flow" => Ok(self.installed().remove(0)),
            _ => Err(format!("{from} is not a plugin source")),
        }
    }

    fn update(&self, name: &str) -> Result<Plugged, String> {
        self.install(&format!("o/{name}"))
    }

    fn remove(&self, _name: &str) -> Result<(), String> {
        Ok(())
    }
}

fn said(asked: &Asked) -> Result<String, String> {
    let mut out = Vec::new();
    told(&Shelved, asked, &mut out)?;
    Ok(String::from_utf8(out).unwrap())
}

#[test]
fn each_answer_is_one_line_saying_what_changed() {
    assert_eq!(
        said(&Asked::List).unwrap(),
        "flow 0.2.0  The flow · offers 2 skills, 1 hook\n"
    );
    assert!(
        said(&Asked::Install("o/flow".into()))
            .unwrap()
            .starts_with("Installed the plugin flow 0.2.0")
    );
    assert!(
        said(&Asked::Update("flow".into()))
            .unwrap()
            .starts_with("Updated the plugin flow to 0.2.0")
    );
    assert_eq!(
        said(&Asked::Remove("flow".into())).unwrap(),
        "Removed the plugin flow.\n"
    );
    assert!(said(&Asked::Install("x".into())).is_err());
}
