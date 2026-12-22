use super::{Block, Network, bridge, name};
use crate::sandbox::{Sandbox, Settings};
use crate::testing::Folder;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::sync::Barrier;

const DOCKER: &str = r#"#!/bin/sh
cd "${0%/*}" || exit 9
echo "$*" >> log
[ "$1" = network ] || exit 0
[ ! -e down ] || { echo "Error: daemon is down" >&2; exit 1; }
case "$2" in
  inspect) [ -e made ] || { echo "Error: no such network" >&2; exit 1; }; cat made ;;
  create)
    [ ! -e refuses ] || { echo "Error: no address pool left" >&2; exit 1; }
    mkdir making 2>/dev/null || { sleep 0.2; echo "Error: network already exists" >&2; exit 1; }
    sleep 0.1
    case "$*" in *enable_icc=false*) echo "bridge $NAMED false" > made.new; mv made.new made ;; esac ;;
esac
"#;

struct Bench(Folder);

impl Bench {
    fn new(label: &str) -> Bench {
        let bench = Bench(Folder::new(label));
        for runtime in ["docker", "podman"] {
            let script = DOCKER.replace("$NAMED", &bridge());
            bench.write(runtime, &script);
            let mode = fs::Permissions::from_mode(0o755);
            fs::set_permissions(bench.at(runtime), mode).unwrap();
        }
        fs::create_dir(bench.at("work")).unwrap();
        bench
    }

    fn at(&self, name: &str) -> String {
        let folder = fs::canonicalize(self.0.text()).unwrap();
        folder.join(name).to_string_lossy().into_owned()
    }

    fn write(&self, name: &str, text: &str) {
        fs::write(self.at(name), text).unwrap();
    }

    fn log(&self) -> String {
        fs::read_to_string(self.at("log")).unwrap_or_default()
    }

    fn sandbox(&self, runtime: &str, network: Network) -> Sandbox {
        let settings = Settings {
            runtime: self.at(runtime),
            image: "image".to_string(),
            network,
            memory: String::new(),
            cpus: String::new(),
            mounts: Vec::new(),
            variables: Vec::new(),
        };
        let mut sandbox = Sandbox::new(settings, &self.at("work"));
        sandbox.block = Block {
            unit: self.at("unit"),
            mark: self.at("mark"),
        };
        sandbox
    }

    fn line(&self, sandbox: &Sandbox) -> Result<String, String> {
        let (command, _) = sandbox.once("true", &self.at("work"), &[])?;
        let words = command.get_args().map(|word| word.to_string_lossy());
        Ok(words.collect::<Vec<_>>().join(" "))
    }
}

fn own() -> String {
    format!("--network {} ", name())
}

#[test]
fn the_sandboxes_share_one_network_where_none_reaches_another() {
    let bench = Bench::new("network-own");
    for _ in 0..2 {
        let (sandbox, told) = bench.sandbox("docker", Network::Own).settled();
        assert_eq!(told, None);
        assert!(bench.line(&sandbox).unwrap().contains(&own()));
    }
    let log = bench.log();
    assert_eq!(log.matches("network create").count(), 1, "{log}");
    assert!(log.contains(&format!("bridge.name={}", bridge())));
    assert!(log.contains("bridge.enable_icc=false"));
    assert!(bridge().len() <= 15);
}

#[test]
fn two_sessions_that_start_at_once_end_on_the_same_network() {
    let bench = Bench::new("network-race");
    let together = Barrier::new(4);
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                let sandbox = bench.sandbox("docker", Network::Own);
                together.wait();
                assert_eq!(sandbox.settled().1, None);
            });
        }
    });
}

#[test]
fn a_network_that_cannot_be_made_is_said_and_the_default_one_is_used() {
    let bench = Bench::new("network-refused");
    bench.write("refuses", "");
    let (sandbox, told) = bench.sandbox("docker", Network::Own).settled();
    let told = told.unwrap();
    assert!(told.contains("other sessions can reach it") && told.contains("no address pool left"));
    assert!(!bench.line(&sandbox).unwrap().contains("--network"));
    let unsaid = bench.line(&bench.sandbox("docker", Network::Own));
    assert!(unsaid.unwrap_err().contains("no network of its own"));
}

#[test]
fn a_network_of_the_same_name_that_lets_containers_talk_is_not_used() {
    let bench = Bench::new("network-other");
    for other in [
        "bridge  ",
        "bridge sb-x false",
        "bridge br0 true",
        "overlay",
    ] {
        bench.write("made", &format!("{other}\n"));
        let (_, told) = bench.sandbox("docker", Network::Own).settled();
        assert!(told.unwrap().contains("docker network rm"), "{other}");
    }
}

#[test]
fn a_network_removed_while_a_session_is_open_is_made_again_or_stops_the_container() {
    let bench = Bench::new("network-pruned");
    let (sandbox, _) = bench.sandbox("docker", Network::Own).settled();
    fs::remove_file(bench.at("made")).unwrap();
    fs::remove_dir(bench.at("making")).unwrap();
    assert!(bench.line(&sandbox).unwrap().contains(&own()));
    bench.write("down", "");
    assert!(bench.line(&sandbox).is_err());
}

#[test]
fn a_server_whose_block_does_not_reach_the_new_network_keeps_the_old_one() {
    let bench = Bench::new("network-block");
    bench.write("unit", "");
    let settled = || bench.sandbox("docker", Network::Own).settled();
    for mark in [None, Some(""), Some("sb-another")] {
        if let Some(mark) = mark {
            bench.write("mark", mark);
        }
        let (sandbox, told) = settled();
        assert!(told.unwrap().contains("cloud update"), "{mark:?}");
        assert!(!bench.line(&sandbox).unwrap().contains("--network"));
        assert!(!bench.log().contains("network create"));
    }
    let started = bench.sandbox("docker", Network::Own);
    assert!(bench.line(&started).is_err());
    for mark in [bridge(), "none".to_string()] {
        bench.write("mark", &format!("{mark}\n"));
        let (sandbox, told) = settled();
        assert_eq!(told, None);
        assert!(bench.line(&sandbox).unwrap().contains(&own()));
    }
}

#[test]
fn off_stays_without_a_network_and_shared_and_podman_ask_for_none() {
    let bench = Bench::new("network-others");
    let line = |runtime: &str, network: Network| {
        let (sandbox, told) = bench.sandbox(runtime, network).settled();
        assert_eq!(told, None);
        bench.line(&sandbox).unwrap()
    };
    for runtime in ["docker", "podman"] {
        assert!(line(runtime, Network::Off).contains("--network none "));
        assert!(!line(runtime, Network::Shared).contains("--network"));
    }
    assert!(!line("podman", Network::Own).contains("--network"));
    assert_eq!(bench.log(), "");
}
