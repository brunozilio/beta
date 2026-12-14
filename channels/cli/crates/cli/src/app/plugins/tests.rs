use super::{Loaded, Shelf, added, joined};
use commands::Plugins;
use commands::views::connectors::catalog::Catalog;
use plugin::guest::{Guest, Offer};
use plugin::manifest::Manifest;
use plugin::peer::Peer;
use plugin::written::Written;
use sdk::{Signer, Signing};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "{}-plugins-{name}-{}",
        sys::brand::name(),
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    folder
}

fn built(folder: &Path, name: &str) {
    let manifest = format!(
        "name = \"{name}\"\nversion = \"1.0.0\"\ndescription = \"A test plugin\"\ncommand = \"run\"\n"
    );
    fs::write(folder.join("plugin.toml"), manifest).unwrap();
    fs::write(folder.join("run"), "#!/bin/sh\nexit 3\n").unwrap();
}

#[test]
fn a_plugin_is_installed_from_its_folder_listed_and_removed() {
    let home = scratch("home");
    let source = scratch("source");
    built(&source, "sample");
    let shelf = Shelf::new(home.to_str().unwrap(), Vec::new());
    let plugged = shelf.install(source.to_str().unwrap()).unwrap();
    assert_eq!(
        (plugged.name.as_str(), plugged.version.as_str()),
        ("sample", "1.0.0")
    );
    assert!(home.join("plugins/sample/run").is_file());
    assert_eq!(shelf.installed().len(), 1);
    assert!(shelf.install(source.to_str().unwrap()).is_ok());
    shelf.remove("sample").unwrap();
    assert!(shelf.installed().is_empty());
    assert!(
        shelf
            .remove("sample")
            .unwrap_err()
            .contains("no plugin named sample")
    );
    fs::remove_dir_all(home).unwrap();
    fs::remove_dir_all(source).unwrap();
}

#[test]
fn a_folder_without_a_manifest_or_its_program_is_not_installed() {
    let home = scratch("empty-home");
    let source = scratch("empty-source");
    let shelf = Shelf::new(home.to_str().unwrap(), Vec::new());
    assert!(
        shelf
            .install(source.to_str().unwrap())
            .unwrap_err()
            .contains("not a plugin")
    );
    built(&source, "sample");
    fs::remove_file(source.join("run")).unwrap();
    assert!(
        shelf
            .install(source.to_str().unwrap())
            .unwrap_err()
            .contains("build the plugin first")
    );
    fs::remove_dir_all(home).unwrap();
    fs::remove_dir_all(source).unwrap();
}

#[test]
fn a_plugin_that_does_not_start_is_named_and_the_program_goes_on() {
    let home = scratch("broken-home");
    let source = scratch("broken-source");
    built(&source, "broken");
    let shelf = Shelf::new(home.to_str().unwrap(), Vec::new());
    shelf.install(source.to_str().unwrap()).unwrap();
    let loaded = added(Vec::new(), home.to_str().unwrap());
    assert!(loaded.providers.is_empty());
    assert_eq!(loaded.problems.len(), 1, "{:?}", loaded.problems);
    assert!(loaded.plugged[0].problem.is_some());
    fs::remove_dir_all(home).unwrap();
    fs::remove_dir_all(source).unwrap();
}

struct Echo;

impl Signer for Echo {
    fn scheme(&self) -> &str {
        "echo"
    }

    fn sign(&self, signing: &Signing) -> Result<String, String> {
        Ok(signing.nonce.to_string())
    }
}

const TRACKER: &str = r#"{"name":"tracker","label":"Tracker","url":"https://t.test","token":"T_TOKEN",
        "asks":[{"key":"T_TOKEN","header":"Token","title":"Its token","secret":true}],
        "probes":[{"path":"/me"}],"about":"GET /me"}"#;

fn opened(name: &str, offer: Offer) -> (plugin::host::Opened, Arc<Peer>) {
    let (host_reads, guest_writes) = std::io::pipe().unwrap();
    let (guest_reads, host_writes) = std::io::pipe().unwrap();
    let guest = Arc::new(Guest::new(offer));
    let peer = Peer::start(
        plugin::host::guest(),
        Box::new(guest_reads),
        Box::new(guest_writes),
        guest,
    );
    let manifest = Manifest {
        name: name.to_string(),
        version: "1.0.0".to_string(),
        description: "Services".to_string(),
        command: "run".to_string(),
    };
    let found = plugin::host::open(manifest, Box::new(host_reads), Box::new(host_writes));
    (found.unwrap(), peer)
}

fn offer() -> Offer {
    let unsafe_one = TRACKER
        .replace("https://t.test", "http://t.test")
        .replace("tracker", "plain");
    Offer {
            signers: vec![Arc::new(Echo)],
            connectors: vec![json::parse(TRACKER).unwrap(), json::parse(&unsafe_one).unwrap()],
            watches: vec![json::parse(
                r#"{"service":"tracker","name":"tracker-new","label":"New tasks","path":"/new","items":"issues","key":"id","title":"summary"}"#,
            )
            .unwrap()],
            ..Offer::default()
        }
}

#[test]
fn a_plugin_adds_its_services_watches_and_signatures_and_a_bad_or_taken_one_is_named() {
    let mut loaded = Loaded {
        providers: Vec::new(),
        problems: Vec::new(),
        plugged: Vec::new(),
        signers: Vec::new(),
        gateways: Vec::new(),
        catalog: Catalog::default(),
        brought: Default::default(),
    };
    let (first, _one) = opened("services", offer());
    joined(&mut loaded, first);
    let (second, _two) = opened("again", offer());
    joined(&mut loaded, second);
    let names: Vec<&str> = loaded
        .catalog
        .presets
        .iter()
        .map(|each| each.name.as_str())
        .collect();
    assert_eq!(names, ["tracker"]);
    assert_eq!(
        loaded.catalog.watching("tracker").map(|each| each.name),
        Some("tracker-new".into())
    );
    assert_eq!(loaded.signers.len(), 1);
    assert!(loaded.catalog.secrets().contains(&"T_TOKEN".to_string()));
    assert_eq!(
        loaded.plugged[0].offers,
        ["echo signatures", "tracker", "tracker-new"]
    );
    let said = loaded.problems.join("\n");
    assert!(
        said.contains(
            "The plugin services offers plain, which was left out: its url starts with https://"
        ),
        "{said}"
    );
    assert!(
        said.contains("The plugin again signs with the echo scheme"),
        "{said}"
    );
    assert!(
        said.contains("already offers a service named tracker"),
        "{said}"
    );
}

#[test]
fn a_plugin_brings_its_skills_and_agents_named_by_their_plugin() {
    let mut loaded = added(Vec::new(), "/nowhere");
    let offer = Offer {
        skills: vec![Written::new("brief", "one"), Written::new("plan", "two")],
        agents: vec![Written::new("manager", "three")],
        ..Offer::default()
    };
    let (first, _one) = opened("agency", offer);
    joined(&mut loaded, first);
    assert_eq!(loaded.plugged[0].offers, ["2 skills", "1 agent"]);
    let names: Vec<(&str, &str)> = loaded
        .brought
        .skills
        .iter()
        .map(|each| (each.plugin.as_str(), each.name.as_str()))
        .collect();
    assert_eq!(names, [("agency", "brief"), ("agency", "plan")]);
    assert_eq!(loaded.brought.agents[0].document, "three");
}
