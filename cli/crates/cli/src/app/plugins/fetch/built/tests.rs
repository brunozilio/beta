use super::super::Reach;
use super::super::source::parse;
use super::super::tests::scratch;
use super::built;
use std::fs;
use std::path::Path;
use std::sync::Mutex;
use testkit::ScriptedHttp;

const MANIFEST: &str =
    "name = \"flow\"\nversion = \"0.3.0\"\ndescription = \"The flow\"\ncommand = \"flow\"\n";

#[test]
fn without_a_build_for_this_platform_the_repository_is_cloned_at_its_tag_and_compiled_here() {
    let home = scratch("built");
    let ran = Mutex::new(Vec::new());
    let run = |program: &str, args: &[&str], folder: &Path| -> Result<String, String> {
        ran.lock()
            .unwrap()
            .push(format!("{program} {}", args.join(" ")));
        match program {
            "git" => {
                let clone = Path::new(args[args.len() - 1]);
                fs::create_dir_all(clone).unwrap();
                fs::write(clone.join("plugin.toml"), MANIFEST).unwrap();
            }
            "make" => {
                let plugins = Path::new(args[1].trim_start_matches("PLUGINS="));
                fs::create_dir_all(plugins.join("flow")).unwrap();
                fs::write(plugins.join("flow/plugin.toml"), MANIFEST).unwrap();
                assert!(folder.ends_with("o-flow"));
            }
            _ => {}
        }
        Ok(String::new())
    };
    let http = ScriptedHttp::default();
    let reach = Reach {
        http: &http,
        run: &run,
    };
    let source = parse("o/flow").unwrap();
    let manifest = built(&reach, &source, Some("v0.3.0"), &home).unwrap();
    assert_eq!(manifest.version, "0.3.0");
    let ran = ran.lock().unwrap().clone();
    let clone = home.join("cache/plugins/o-flow");
    assert_eq!(ran[0], "cargo --version");
    assert_eq!(
        ran[1],
        format!(
            "git clone --depth 1 --branch v0.3.0 -- https://github.com/o/flow.git {}",
            clone.display()
        )
    );
    assert_eq!(
        ran[2],
        format!("make compile PLUGINS={}", home.join("plugins").display())
    );
}

#[test]
fn without_cargo_it_says_what_to_install_and_clones_nothing() {
    let home = scratch("uncompiled");
    let run = |program: &str, _args: &[&str], _folder: &Path| -> Result<String, String> {
        match program {
            "cargo" => Err("cannot run cargo".to_string()),
            other => panic!("{other} ran"),
        }
    };
    let http = ScriptedHttp::default();
    let reach = Reach {
        http: &http,
        run: &run,
    };
    let refused = built(&reach, &parse("o/flow").unwrap(), None, &home).unwrap_err();
    assert!(
        refused.contains("install Rust from https://rustup.rs"),
        "{refused}"
    );
}
