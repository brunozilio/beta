use super::{World, all_ok, played, with_app};
use ::commands::handle;
use builtin::tools::lsp::bundle::{Bundle, Launch, Runtime};
use sdk::ports::Files;

const ARCHIVE: &[u8] = include_bytes!("../fixtures/hello.tar.gz");
const SHA256: &str = "f271dc84499fdb23c364a38d809182da24be8a9e581cc2fb2ea85edf7dccf246";

fn manifest(server: &str) -> &'static str {
    format!(
        "server = \"{server}\"\nversion = \"1.3.0\"\nlicense = \"MIT\"\n\n[[archive]]\nplatform = \"any\"\nurl = \"https://x.test/{server}.tar.gz\"\nsha256 = \"{SHA256}\"\nprogram = \"hello/hello\"\n"
    )
    .leak()
}

fn bundled() -> World {
    World {
        bundles: vec![
            Bundle {
                language: "java",
                label: "Java",
                extensions: &[".java"],
                runtime: Runtime::Java(21),
                launch: Launch::Jdtls,
                manifest: manifest("jdtls"),
                archive: ARCHIVE,
            },
            Bundle {
                language: "python",
                label: "Python",
                extensions: &[".py", ".pyi"],
                runtime: Runtime::Native,
                launch: Launch::Program(&["server"]),
                manifest: manifest("ty"),
                archive: ARCHIVE,
            },
        ],
        ..World::default()
    }
}

fn config(world: &World) -> String {
    world.disk.read("/home/config.json").unwrap_or_default()
}

#[test]
fn lsp_installs_a_bundled_server_makes_it_available_at_once_and_removes_it() {
    let world = bundled();
    world
        .disk
        .write("/home/lsp/ty/1.3.0/hello/hello", "#!/bin/sh")
        .unwrap();
    let available = with_app(&world, 0, false, |app| {
        all_ok(&[handle(app, "/lsp"), handle(app, "/lsp python")]);
        app.languages.servers.configured()
    });
    assert!(available);
    let saved = config(&world);
    assert!(
        saved.contains(r#""lsp":{"python":{"command":"/home/lsp/ty/1.3.0/hello/hello","args":["server"],"extensions":[".py",".pyi"]}}"#),
        "{saved}"
    );
    let results = played(
        &world,
        0,
        &[
            "/lsp",
            "/lsp python",
            "/model",
            "/lsp remove python",
            "/lsp remove python",
        ],
    );
    all_ok(&results[..4]);
    assert!(results[4].as_ref().unwrap_err().contains("not installed"));
    let shown = world.sink.text();
    for expected in [
        "Python                     available (ty 1.3.0)",
        "Installed the Python language server (ty 1.3.0). code_nav answers for .py .pyi files now.",
        "Python                     ✓ installed 1.3.0",
        "The Python language server is already installed (ty 1.3.0).",
        "Removed the Python language server.",
    ] {
        assert!(shown.contains(expected), "{expected}\n{shown}");
    }
    assert!(!config(&world).contains(r#""lsp""#), "{}", config(&world));
    let commands = world.disk.commands();
    assert!(commands.contains(&"tar -xzf 'server.tar.gz'".to_string()));
    assert_eq!(commands.last().unwrap(), "rm -rf '/home/lsp/ty'");
}

#[test]
fn lsp_refuses_java_without_a_recent_runtime_and_names_what_it_found() {
    let world = bundled();
    world
        .disk
        .output(0, "openjdk version \"17.0.9\" 2023-10-17");
    world.disk.output(1, "Unable to locate a Java Runtime.");
    let results = played(
        &world,
        0,
        &["/lsp java", "/lsp java", "/lsp ruby", "/lsp a b c"],
    );
    let first = results[0].as_ref().unwrap_err();
    assert!(first.contains("needs Java 21+, found 17"), "{first}");
    assert!(results[1].as_ref().unwrap_err().contains("found none"));
    assert!(
        results[2]
            .as_ref()
            .unwrap_err()
            .contains("use one of: java, python")
    );
    assert!(
        results[3]
            .as_ref()
            .unwrap_err()
            .contains("/lsp remove <language>")
    );
    assert!(
        !world
            .disk
            .commands()
            .iter()
            .any(|each| each.starts_with("tar"))
    );
}

#[test]
fn lsp_in_a_build_without_bundled_servers_says_how_to_get_them() {
    let world = World::default();
    all_ok(&played(&world, 0, &["/lsp", "/lsp java"]));
    assert!(world.sink.text().contains("build it with make compile"));
}

#[test]
fn lsp_offers_an_update_when_an_older_version_is_installed_and_removes_the_old_one() {
    let world = bundled();
    world
        .disk
        .write(
            "/home/config.json",
            r#"{"lsp":{"python":{"command":"/home/lsp/ty/1.2.0/hello/hello","extensions":[".py"]}}}"#,
        )
        .unwrap();
    world
        .disk
        .write("/home/lsp/ty/1.2.0/hello/hello", "old")
        .unwrap();
    world
        .disk
        .write("/home/lsp/ty/1.3.0/hello/hello", "new")
        .unwrap();
    all_ok(&played(&world, 0, &["/lsp", "/lsp python"]));
    assert!(
        world
            .sink
            .text()
            .contains("✓ installed 1.2.0, 1.3.0 bundled: update it")
    );
    assert!(config(&world).contains("/home/lsp/ty/1.3.0/hello/hello"));
    assert_eq!(
        world.disk.commands().last().unwrap(),
        "rm -rf '/home/lsp/ty/1.2.0'"
    );
}
