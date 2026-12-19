use super::{Loaded, Shelf, added, joined};
use commands::Plugins;
use commands::views::connectors::catalog::Catalog;
use plugin::guest::{Guest, Offer};
use plugin::manifest::Manifest;
use plugin::peer::Peer;
use plugin::written::Written;
use signing::{Signer, Signing};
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
    let shelf = Shelf::new(home.to_str().unwrap(), Vec::new(), Vec::new());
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
    let shelf = Shelf::new(home.to_str().unwrap(), Vec::new(), Vec::new());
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
    let shelf = Shelf::new(home.to_str().unwrap(), Vec::new(), Vec::new());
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
        page: None,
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
                r#"{"service":"tracker","name":"tracker-new","label":"New tasks","path":"/new","items":"issues","key":"id","title":"summary","prompt":"Triage the new task."}"#,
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
        sign_ins: Vec::new(),
        gateways: Vec::new(),
        catalog: Catalog::default(),
        brought: Default::default(),
    };
    let (first, _one) = opened("services", offer());
    joined(&mut loaded, first, "/nowhere");
    let (second, _two) = opened("again", offer());
    joined(&mut loaded, second, "/nowhere");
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
    joined(&mut loaded, first, "/nowhere");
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

fn signed(_ctx: &sdk::Ctx) -> Result<sdk::Config, String> {
    Ok(sdk::Config {
        api_key: "signed".to_string(),
        ..sdk::Config::default()
    })
}

#[test]
fn a_plugin_provider_signs_in_through_the_shelf_and_brings_its_tiers() {
    let mut loaded = added(Vec::new(), scratch("signing").to_str().unwrap());
    let offer = Offer {
        providers: vec![Arc::new(testkit::Lines)],
        sign_ins: vec![("lines", signed)],
        tiers: vec![["lines", "small", "m1"]],
        ..Offer::default()
    };
    let (plugged, _peer) = opened("lines", offer);
    joined(&mut loaded, plugged, "/nowhere");
    let tiers: Vec<(&str, &str)> = loaded
        .brought
        .tiers
        .iter()
        .map(|each| (each.tier.as_str(), each.model.as_str()))
        .collect();
    assert_eq!(tiers, [("small", "m1")]);
    let shelf = Shelf::new("/nowhere", Vec::new(), loaded.sign_ins.clone());
    let bench = testkit::Bench::default();
    let config = shelf.sign_in("lines", &bench.ctx()).unwrap();
    assert_eq!(config.api_key, "signed");
    let refused = shelf.sign_in("other", &bench.ctx()).unwrap_err();
    assert!(refused.contains("there is no sign-in"), "{refused}");
}

struct Named(&'static str);

impl sdk::Tool for Named {
    fn name(&self) -> &'static str {
        self.0
    }

    fn description(&self) -> &'static str {
        "A tool of a plugin"
    }

    fn schema(&self) -> json::schema::Schema {
        json::schema::Schema::Object(Vec::new())
    }

    fn read_only(&self) -> bool {
        true
    }

    fn run(&self, _ctx: &sdk::ToolCtx, _args: &json::Value) -> Result<String, String> {
        Ok(self.0.to_string())
    }
}

struct Held;

impl sdk::Hook for Held {
    fn name(&self) -> &str {
        "held"
    }

    fn event(&self) -> &str {
        "PreToolUse"
    }

    fn run(
        &self,
        _ctx: &sdk::HookCtx,
        _event: &sdk::hook::Event,
    ) -> Result<sdk::HookResult, String> {
        Ok(sdk::HookResult::default())
    }
}

fn lending() -> Offer {
    Offer {
        tools: vec![Arc::new(Named("Read")), Arc::new(Named("Survey"))],
        hooks: vec![Arc::new(Held)],
        models: vec![
            plugin::model::Model::new("execute", "taken"),
            plugin::model::Model::new("audit", "the auditors"),
        ],
        ..Offer::default()
    }
}

#[test]
fn a_plugin_lends_its_tools_hooks_and_model_roles_and_a_taken_one_is_named() {
    let mut loaded = added(Vec::new(), "/nowhere");
    let (first, _one) = opened("flow", lending());
    joined(&mut loaded, first, "/nowhere");
    let (second, _two) = opened("again", lending());
    joined(&mut loaded, second, "/nowhere");
    let tools: Vec<&str> = loaded
        .brought
        .tools
        .iter()
        .map(|each| each.name())
        .collect();
    assert_eq!(tools, ["Survey"]);
    assert_eq!(loaded.brought.hooks.len(), 1);
    let roles: Vec<(&str, &str)> = loaded
        .brought
        .roles
        .iter()
        .map(|each| (each.plugin.as_str(), each.name.as_str()))
        .collect();
    assert_eq!(roles, [("flow", "audit")]);
    assert_eq!(
        loaded.plugged[0].offers,
        ["1 tool", "1 hook", "1 model role"]
    );
    let said = loaded.problems.join("\n");
    for named in [
        "The plugin flow offers the tool Read, which this program already has",
        "The plugin again offers the tool Survey, which this program already has",
        "The plugin again offers the hook held, which another plugin already offers",
        "The plugin flow offers the execute model, which this program already has",
        "The plugin again offers the audit model, which this program already has",
    ] {
        assert!(said.contains(named), "{named}\n{said}");
    }
    let shelf = Shelf::new("/nowhere", Vec::new(), Vec::new()).with_roles(loaded.brought.roles);
    assert_eq!(shelf.models()[0].about, "the auditors");
}

#[test]
fn a_plugin_ships_its_workflows_to_the_home_for_the_runs_to_find() {
    let home = scratch("flows-home");
    let home_text = home.to_str().unwrap();
    fs::create_dir_all(home.join("plugins/ops")).unwrap();
    fs::write(home.join("plugins/ops/plugin.toml"), "name = \"ops\"").unwrap();
    let mut loaded = added(Vec::new(), "/nowhere");
    let flow = plugin::written::Flow {
        name: "nightly".to_string(),
        document: "---\nname: nightly\ndescription: Run the nightly checks\n---\n".to_string(),
        flow: r#"{"start":"go","nodes":[{"id":"go","kind":"step"}],"steps":{"go":{"run":"true"}}}"#
            .to_string(),
    };
    let offer = Offer {
        workflows: vec![flow],
        ..Offer::default()
    };
    let (first, _one) = opened("ops", offer);
    joined(&mut loaded, first, home_text);
    assert_eq!(loaded.plugged[0].offers, ["1 workflow"]);
    let found = builtin::workflows::shipped(&local::files::Files, home_text);
    assert_eq!(found.problems, Vec::<String>::new());
    assert_eq!(found.workflows[0].name, "nightly");
    fs::remove_dir_all(home).unwrap();
}

fn describing(folder: &Path, name: &str, workflow: &str) {
    built(folder, name);
    let flow = r#"{\"start\":\"go\",\"nodes\":[{\"id\":\"go\",\"kind\":\"step\"}],\"steps\":{\"go\":{\"run\":\"true\"}}}"#;
    let document = format!("---\\nname: {workflow}\\ndescription: Shipped\\n---\\n");
    let answer = format!(
        r#"{{"id":ID,"result":{{"protocol":1,"workflows":[{{"name":"{workflow}","document":"{document}","flow":"{flow}"}}]}}}}"#
    );
    fs::write(folder.join("answer"), format!("{answer}\n")).unwrap();
    let script = "#!/bin/sh\nread line\nid=$(echo \"$line\" | /usr/bin/sed 's/.*\"id\": *\\([0-9]*\\).*/\\1/')\n/usr/bin/sed \"s/ID/$id/\" answer\n/bin/cat >/dev/null\n";
    fs::write(folder.join("run"), script).unwrap();
    let mut mode = fs::metadata(folder.join("run")).unwrap().permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut mode, 0o755);
    fs::set_permissions(folder.join("run"), mode).unwrap();
}

#[test]
fn a_plugin_installed_without_a_session_has_its_workflows_kept_when_runs_look() {
    let home = scratch("refresh-home");
    let home_text = home.to_str().unwrap();
    let folder = home.join("plugins/ops");
    fs::create_dir_all(&folder).unwrap();
    describing(&folder, "ops", "nightly");
    assert_eq!(super::refreshed(home_text), Vec::<String>::new());
    let found = builtin::workflows::shipped(&local::files::Files, home_text);
    assert_eq!(found.workflows.len(), 1);
    assert_eq!(found.workflows[0].name, "nightly");
    fs::remove_file(folder.join("answer")).unwrap();
    assert_eq!(super::refreshed(home_text), Vec::<String>::new());
    assert_eq!(
        builtin::workflows::shipped(&local::files::Files, home_text)
            .workflows
            .len(),
        1
    );
    fs::remove_dir_all(home).unwrap();
}
