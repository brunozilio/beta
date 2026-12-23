use super::server::{KNOWS, Server};
use std::process::Command;

const UNIT: &str = "units/thing-metadata-block.service";
const TABLES: &str = "asked=$2; shift 2; case \"$1\" in DOCKER-USER | INPUT) ;; *) exit 1 ;; esac; [ ! -e \"$ROOT/none\" ] || exit 1\n\
    rules=\"$ROOT/${0##*/}.rules\"; touch \"$rules\"\n\
    case \"$asked\" in\n\
    -C) grep -qxF -e \"$*\" \"$rules\" ;;\n\
    -I) { echo \"$*\"; cat \"$rules\"; } >\"$rules.new\"; mv \"$rules.new\" \"$rules\" ;;\n\
    -D) grep -qxF -e \"$*\" \"$rules\" || exit 1; grep -vxF -e \"$*\" \"$rules\" >\"$rules.new\"; mv \"$rules.new\" \"$rules\" ;;\n\
    *) exit 2 ;;\n\
    esac\n";
const BY_HAND: &str = "DOCKER-USER -i docker0 -d 169.254.169.254 -j REJECT";
const MARK: &str = "thing-metadata-block";
const HOST: [&str; 2] = [
    "INPUT -i sb-thing -p tcp -m conntrack --ctstate NEW -m multiport ! --dports 53,80,443 -j REJECT",
    "INPUT -i sb-thing -p udp ! --dport 53 -m conntrack --ctstate NEW -j REJECT",
];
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
    for on in ["docker0", "sb-thing"] {
        for address in ADDRESSES {
            for kind in ["tcp", "udp"] {
                wanted.push(format!(
                    "DOCKER-USER -i {on} -d {address} -p {kind} ! --dport 53 -j REJECT"
                ));
            }
        }
    }
    wanted.extend(HOST.map(str::to_string));
    wanted.reverse();
    assert_eq!(rules.lines().collect::<Vec<_>>(), wanted);
    let six = read(&server, "ip6tables.rules");
    assert_eq!(six.lines().count(), 12);
    assert!(six.contains("-i sb-thing -d fd00:ec2::254 -p tcp"));
    assert_eq!(read(&server, MARK), "sb-thing\n");
    assert!(runs(&server, "ExecStart="));
    assert_eq!(read(&server, "iptables.rules"), rules);
    assert!(!read(&server, UNIT).contains("ExecStop"));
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
    assert_eq!(read(&server, MARK), "none\n");
    let told = || {
        let done = server.asked("status", &[], &[]);
        assert!(done.status.success(), "{done:?}");
        String::from_utf8(done.stdout).unwrap()
    };
    assert_eq!(told().matches("metadata service").count(), 1);
    std::fs::remove_file(server.root.join("is-active.no")).unwrap();
    server.write(MARK, "sb-thing\n");
    assert!(!told().contains("metadata"));
}

#[test]
fn the_guard_reaches_the_new_bridge_before_the_program_that_uses_it_starts() {
    let server = guarded("guard-order");
    let order = "case \"$*\" in *metadata-block*) what=guard ;; *thing-update*) exit 0 ;; restart*) what=program ;; *) exit 0 ;; esac\n\
        case \"$1\" in restart) echo \"$what\" >>\"$ROOT/log\" ;; esac\n";
    server.program("stub/systemctl", order);
    let (_, log) = server.update(&[], &[]);
    let kept = log
        .iter()
        .filter(|line| ["guard", "program"].contains(&line.as_str()));
    assert_eq!(kept.collect::<Vec<_>>(), ["guard", "program"]);
}

#[test]
fn a_half_made_guard_says_neither_that_it_covers_the_bridge_nor_that_there_is_none() {
    let server = guarded("guard-half");
    server.update(&[], &[]);
    let half = TABLES.replace("-I) {", "-I) case \"$*\" in *sb-thing*) exit 1 ;; esac; {");
    server.program("stub/iptables", &half);
    assert!(!runs(&server, "ExecStart="));
    assert!(!server.root.join(MARK).exists());
}

#[test]
fn status_tells_of_a_guard_that_covers_only_the_old_network_or_lost_its_rules() {
    let server = guarded("guard-status");
    server.update(&[], &[]);
    assert!(runs(&server, "ExecStart="));
    let warned = || {
        let done = server.asked("status", &[], &[]);
        String::from_utf8(done.stdout).unwrap().contains("metadata")
    };
    server.write("free", "");
    assert!(!warned());
    let rules = read(&server, "iptables.rules");
    let old = rules.lines().filter(|line| !line.contains("sb-thing"));
    server.write("iptables.rules", &old.collect::<Vec<_>>().join("\n"));
    assert!(warned());
    server.write("iptables.rules", &rules);
    assert!(!warned());
    std::fs::remove_file(server.root.join(MARK)).unwrap();
    assert!(warned());
}
