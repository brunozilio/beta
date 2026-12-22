use super::server::{KNOWS, Server};
use std::process::Command;

const UNIT: &str = "units/thing-metadata-block.service";
const TABLES: &str = "asked=$2; shift 2; [ \"$1\" = DOCKER-USER ] || exit 1; [ ! -e \"$ROOT/none\" ] || exit 1\n\
    rules=\"$ROOT/${0##*/}.rules\"; touch \"$rules\"\n\
    case \"$asked\" in\n\
    -C) grep -qxF -e \"$*\" \"$rules\" ;;\n\
    -I) { echo \"$*\"; cat \"$rules\"; } >\"$rules.new\"; mv \"$rules.new\" \"$rules\" ;;\n\
    -D) grep -qxF -e \"$*\" \"$rules\" || exit 1; grep -vxF -e \"$*\" \"$rules\" >\"$rules.new\"; mv \"$rules.new\" \"$rules\" ;;\n\
    *) exit 2 ;;\n\
    esac\n";
const BY_HAND: &str = "DOCKER-USER -i docker0 -d 169.254.169.254 -j REJECT";
const ADDRESSES: [&str; 6] = [
    "169.254.169.254",
    "169.254.170.2",
    "169.254.170.23",
    "169.254.0.23",
    "169.254.42.42",
    "100.100.100.200",
];

fn read(server: &Server, name: &str) -> String {
    std::fs::read_to_string(server.root.join(name)).unwrap_or_default()
}

fn runs(server: &Server, step: &str) -> bool {
    let unit = read(server, UNIT);
    let lines = unit.lines().filter_map(|line| line.strip_prefix(step));
    let path = std::env::var("PATH").unwrap_or_default();
    let root = server.root.to_string_lossy();
    let mut whole = true;
    for line in lines {
        let (may_fail, line) = match line.strip_prefix('-') {
            Some(line) => (true, line),
            None => (false, line),
        };
        let script = line.strip_prefix("/bin/sh -c '").unwrap();
        let script = script.strip_suffix('\'').unwrap().replace("$$", "$");
        assert!(!script.contains(['%', '\\', '\'']), "{script}");
        let mut command = Command::new("sh");
        command.args(["-c", &script]);
        let command = command.env("PATH", format!("{root}/stub:{path}"));
        let done = command.env("ROOT", &*root).output().unwrap();
        whole = whole && (may_fail || done.status.success());
    }
    whole
}

fn guarded(name: &str) -> Server {
    let server = Server::open(name, KNOWS);
    for tool in ["iptables", "ip6tables"] {
        server.program(&format!("stub/{tool}"), TABLES);
    }
    server
}

#[test]
fn an_update_sets_up_the_guard_once_and_leaves_it_alone_after_that() {
    let server = guarded("guard-once");
    server.update(&[], &[]);
    let asked = read(&server, "guard");
    let wanted = [
        "enable thing-metadata-block.service",
        "restart thing-metadata-block.service",
    ];
    assert_eq!(asked.lines().collect::<Vec<_>>(), wanted);
    let unit = read(&server, UNIT);
    for line in [
        "After=docker.service",
        "PartOf=docker.service",
        "WantedBy=docker.service",
        "RemainAfterExit=yes",
    ] {
        assert!(unit.contains(line), "{line}");
    }
    server.write("guard", "");
    server.update(&[], &[]);
    let again = read(&server, "guard");
    assert_eq!(again, "is-active --quiet thing-metadata-block.service\n");
    server.write("is-active.no", "");
    server.update(&[], &[]);
    assert!(read(&server, "guard").contains("restart"));
}

#[test]
fn the_rules_reach_only_the_metadata_addresses_and_never_dns() {
    let server = guarded("guard-rules");
    server.update(&[], &[]);
    assert!(runs(&server, "ExecStart="));
    let rules = read(&server, "iptables.rules");
    let mut wanted: Vec<String> = Vec::new();
    for address in ADDRESSES {
        for kind in ["tcp", "udp"] {
            wanted.push(format!(
                "DOCKER-USER -i docker0 -d {address} -p {kind} ! --dport 53 -j REJECT"
            ));
        }
    }
    wanted.reverse();
    assert_eq!(rules.lines().collect::<Vec<_>>(), wanted);
    let six = read(&server, "ip6tables.rules");
    assert_eq!(six.lines().count(), 6);
    assert!(six.contains("-d fd00:ec2::254 -p tcp"));
    assert!(runs(&server, "ExecStart="));
    assert_eq!(read(&server, "iptables.rules"), rules);
    assert!(runs(&server, "ExecStop="));
    assert_eq!(read(&server, "iptables.rules"), "");
    assert_eq!(read(&server, "ip6tables.rules"), "");
}

#[test]
fn the_unit_and_the_rule_someone_made_by_hand_are_taken_over() {
    let server = guarded("guard-adopted");
    server.write(UNIT, "[Service]\nExecStart=/sbin/iptables\n");
    let kept = "DOCKER-USER -s 10.0.0.9 -j DROP";
    server.write("iptables.rules", &format!("{BY_HAND}\n{BY_HAND}\n{kept}\n"));
    server.update(&[], &[]);
    assert!(runs(&server, "ExecStart="));
    let rules = read(&server, "iptables.rules");
    assert!(!rules.lines().any(|line| line == BY_HAND), "{rules}");
    assert!(rules.contains("169.254.169.254 -p tcp") && rules.ends_with(&format!("{kept}\n")));
}

#[test]
fn a_server_where_it_cannot_be_done_is_updated_all_the_same_and_status_says_so() {
    let server = guarded("guard-none");
    server.write("restart.no", "");
    server.write("is-active.no", "");
    let (said, log) = server.update(&[], &[]);
    assert!(said.ends_with("thing v0.2.0 is running.\n"), "{said}");
    assert!(log.contains(&"restart v0.2.0".to_string()));
    server.write("none", "");
    assert!(!runs(&server, "ExecStart="));
    let told = || {
        let done = server.asked("status", &[], &[]);
        assert!(done.status.success(), "{done:?}");
        String::from_utf8(done.stdout).unwrap()
    };
    assert_eq!(told().matches("metadata service").count(), 1);
    std::fs::remove_file(server.root.join("is-active.no")).unwrap();
    assert!(!told().contains("metadata"));
}
