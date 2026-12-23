use super::{Account, Author, own};
use crate::board::Asked;
use crate::card::Card;
use crate::hub;
use crate::owners::Owner;
use crate::people::Person;
use crate::projects::checked;
use crate::tasks::{open, path_of, trees_of};
use crate::testing::{Folk, Scratch, parsed, repository, stubbed};
use crate::value::{string, text};
use crate::{Board, Opening};
use access::Role;
use json::Value;
use std::fs;
use std::io::Write;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

const GH: &str = r##"#!/bin/sh
echo "gh $*" >> "$DIR/log"
case "$*" in
  "api user") cat "$DIR/server.json" 2>/dev/null || { cat "$DIR/why" >&2; exit 1; } ;;
  "auth token --hostname github.com") [ -f "$DIR/token" ] ;;
esac
"##;
const SERVER: &str = r#"{"login":"boss","name":"Boss","id":1}"#;
const ANA: &str = r#"{"login":"ana","name":"Ana","id":7}"#;
const HERS: &str = "Ana <7+ana@users.noreply.github.com>";
const WRITES: &str = "PUT /api/github/author";

struct Ids;

impl sdk::ports::Random for Ids {
    fn token(&self, length: usize) -> String {
        "a".repeat(length)
    }

    fn uuid(&self) -> String {
        "00000000-0000-4000-8000-000000000000".to_string()
    }
}

struct Bench {
    folder: Scratch,
    board: Arc<Board>,
}

impl Drop for Bench {
    fn drop(&mut self) {
        self.board.stop();
    }
}

fn bench(name: &str) -> Bench {
    let folder = Scratch::new(name);
    folder.write("agent", "#!/bin/sh\nwhile read -r line; do :; done\n");
    fs::set_permissions(folder.0.join("agent"), fs::Permissions::from_mode(0o755)).unwrap();
    let mut environment = stubbed(&folder, GH);
    environment.retain(|(name, _)| !name.starts_with("GIT_"));
    let global = format!("{}/gitconfig", folder.text());
    environment.push(("GIT_CONFIG_GLOBAL".to_string(), global));
    environment.push(("GIT_CONFIG_NOSYSTEM".to_string(), "1".to_string()));
    let acts = folder.0.join("acts");
    let noted: crate::Noted = Arc::new(move |person, did, fields| {
        let mut file = fs::OpenOptions::new();
        let mut file = file.append(true).create(true).open(&acts).unwrap();
        writeln!(file, "{} {did} {fields:?}", person.id).unwrap();
    });
    let board = Board::open(Opening {
        home: folder.0.join("home"),
        program: folder.0.join("agent"),
        workspace: folder.0.clone(),
        environment,
        http: Arc::new(testkit::ScriptedHttp::default()),
        random: Arc::new(Ids),
        noted,
        people: Arc::new(Folk::with(&[("ana", Role::Admin)])),
    });
    Bench {
        board: board.unwrap(),
        folder,
    }
}

fn person(id: &str, role: Role) -> Person {
    Person {
        id: id.to_string(),
        name: id.to_string(),
        role,
        alone: false,
    }
}

impl Bench {
    fn connects(&self, who: &Person) {
        let at = hub::folder(&self.folder.0.join("home"), &Owner::from(who));
        fs::create_dir_all(&at).unwrap();
        fs::write(at.join("who.json"), ANA).unwrap();
    }

    fn call(&self, who: &Person, (line, body): (&str, &str)) -> (u16, Value) {
        let (method, path) = line.split_once(' ').unwrap();
        let asked = Asked {
            method,
            path,
            query: "",
            body: body.as_bytes(),
        };
        let reply = self.board.answer(&asked, who);
        let told = parsed(&String::from_utf8(reply.body).unwrap());
        (reply.status, told)
    }

    fn author(&self, who: &Person) -> String {
        let Author { name, email } = self.board.flow.author(Some(&Owner::from(who)));
        format!("{name} <{email}>")
    }

    fn task(&self, who: &Person) -> Card {
        let root = &self.folder;
        let flow = &self.board.flow;
        let body = format!(r#"{{"name":"Shop","folders":["{}/repos"]}}"#, root.text());
        let project = checked(&flow.programs, &parsed(&body), ("p", None)).unwrap();
        let mut card = Card::blank("abcdef-1", vec![("title", string("Ship"))]);
        who.takes(&mut card);
        let repos = project.repositories();
        let made = open(&flow.programs, &card, (&repos, &root.0.join("data"))).unwrap();
        for (name, value) in made {
            card.set(name, value);
        }
        card
    }

    fn git(&self, line: &[&str], at: &Path) -> (bool, String) {
        let line = [&["git"], line].concat();
        let ran = self.board.flow.programs.run(&line, at);
        (ran.ok, ran.out.trim().to_string())
    }

    fn commits(&self, card: &Card) -> Option<String> {
        let at = path_of(&trees_of(card)[0]);
        let made = ["commit", "--quiet", "--allow-empty", "-m", "work"];
        let shown = ["log", "-1", "--format=%an <%ae>|%cn <%ce>"];
        let made = self.git(&made, &at).0;
        made.then(|| self.git(&shown, &at).1)
    }
}

#[test]
fn a_task_commits_as_the_agent_when_nobody_said_who_signs() {
    let bench = bench("signing-nobody");
    repository(&bench.folder.0.join("repos/api"));
    let owner = person("root", Role::Owner);
    let card = bench.task(&owner);
    assert_eq!(bench.commits(&card), None);
    bench.board.flow.signed(&card).unwrap();
    let agent = sys::brand::coauthor();
    assert_eq!(bench.commits(&card), Some(format!("{agent}|{agent}")));
    let repo = bench.folder.0.join("repos/api");
    assert_eq!(bench.git(&["config", "user.email"], &repo).1, "");
}

#[test]
fn a_change_of_author_reaches_the_task_that_is_already_open() {
    let bench = bench("signing-again");
    repository(&bench.folder.0.join("repos/api"));
    let ana = person("ana", Role::Operator);
    bench.connects(&ana);
    let card = bench.task(&ana);
    bench.board.flow.signed(&card).unwrap();
    assert_eq!(bench.commits(&card), Some(format!("{HERS}|{HERS}")));
    let body = r#"{"name":"Ana Lima","email":"ana@example.com"}"#;
    assert_eq!(bench.call(&ana, (WRITES, body)).0, 200);
    bench.board.flow.signed(&card).unwrap();
    let now = "Ana Lima <ana@example.com>";
    assert_eq!(bench.commits(&card), Some(format!("{now}|{now}")));
}

#[test]
fn an_author_git_cannot_write_stops_the_turn_and_never_mixes_two_people() {
    let bench = bench("signing-fails");
    repository(&bench.folder.0.join("repos/api"));
    let ana = person("ana", Role::Operator);
    bench.connects(&ana);
    let card = bench.task(&ana);
    let refuses = |line: &str| {
        let stub = format!(
            "#!/bin/sh\ncase \"$*\" in {line}) echo \"no room\" >&2; exit 1 ;; esac\nPATH=\"${{PATH#*:}}\" exec git \"$@\"\n"
        );
        bench.folder.write("bin/git", &stub);
        let git = bench.folder.0.join("bin/git");
        fs::set_permissions(git, fs::Permissions::from_mode(0o755)).unwrap();
    };
    let email = "\"config --worktree user.email \"*";
    let signed = || bench.board.flow.signed(&card);
    refuses("\"config --local extensions\"*");
    assert!(signed().unwrap_err().contains("no room"));
    refuses(email);
    let why = signed().unwrap_err();
    assert!(why.starts_with("git could not set the author of the commits in "));
    assert_eq!(bench.commits(&card), None);
    refuses("nothing");
    signed().unwrap();
    let body = r#"{"name":"Ana Lima","email":"ana@example.com"}"#;
    assert_eq!(bench.call(&ana, (WRITES, body)).0, 200);
    refuses(email);
    signed().unwrap_err();
    assert_eq!(bench.commits(&card), Some(format!("{HERS}|{HERS}")));
    refuses("nothing");
    signed().unwrap();
    let now = "Ana Lima <ana@example.com>";
    assert_eq!(bench.commits(&card), Some(format!("{now}|{now}")));
}

#[test]
fn a_repository_with_an_author_of_its_own_keeps_it() {
    let bench = bench("signing-own");
    let repo = bench.folder.0.join("repos/api");
    repository(&repo);
    for (key, value) in [("user.name", "Team"), ("user.email", "team@example.com")] {
        assert!(bench.git(&["config", key, value], &repo).0);
    }
    let card = bench.task(&person("root", Role::Owner));
    bench.board.flow.signed(&card).unwrap();
    let team = "Team <team@example.com>";
    assert_eq!(bench.commits(&card), Some(format!("{team}|{team}")));
    let apart = ["config", "extensions.worktreeConfig"];
    assert_eq!(bench.git(&apart, &repo).1, "");
}

#[test]
fn a_repository_that_names_its_folder_or_a_link_in_the_way_is_left_alone() {
    let bench = bench("signing-apart");
    let repo = bench.folder.0.join("repos/api");
    repository(&repo);
    let card = bench.task(&person("root", Role::Owner));
    let at = path_of(&trees_of(&card)[0]);
    let named = repo.to_string_lossy().into_owned();
    assert!(bench.git(&["config", "core.worktree", &named], &repo).0);
    bench.board.flow.signed(&card).unwrap();
    let top = bench.git(&["rev-parse", "--show-toplevel"], &at).1;
    assert_eq!(top, at.to_string_lossy());
    assert!(bench.git(&["config", "--unset", "core.worktree"], &repo).0);
    let admin = toolbox::worktree::linked(&at).unwrap().admin;
    bench.folder.write("elsewhere", "");
    symlink(
        bench.folder.0.join("elsewhere"),
        admin.join("config.worktree"),
    )
    .unwrap();
    bench.board.flow.signed(&card).unwrap();
    assert_eq!(bench.folder.read("elsewhere"), "");
}

#[test]
fn whoever_runs_the_server_signs_with_its_git_and_then_with_its_github() {
    let bench = bench("signing-server");
    let [owner, admin] = [("root", Role::Owner), ("bia", Role::Admin)];
    let (owner, admin) = (person(owner.0, owner.1), person(admin.0, admin.1));
    bench.folder.write("server.json", SERVER);
    let boss = "Boss <1+boss@users.noreply.github.com>";
    assert_eq!(
        [bench.author(&owner), bench.author(&admin)],
        [boss, boss].map(str::to_string)
    );
    let asked = bench.folder.read("log");
    let asked = asked.lines().filter(|line| *line == "gh api user");
    assert_eq!(asked.count(), 1);
    let git = "[user]\n\tname = Host\n\temail = host@example.com\n";
    bench.folder.write("gitconfig", git);
    assert_eq!(bench.author(&owner), "Host <host@example.com>");
    bench.connects(&admin);
    assert_eq!(bench.author(&admin), HERS);
}

#[test]
fn a_person_who_does_not_run_the_server_never_signs_with_its_name() {
    let bench = bench("signing-other");
    bench.folder.write("server.json", SERVER);
    let git = "[user]\n\tname = Host\n\temail = host@example.com\n";
    bench.folder.write("gitconfig", git);
    let ana = person("ana", Role::Operator);
    assert_eq!(bench.author(&ana), sys::brand::coauthor());
    let body = r#"{"name":"Ana","email":""}"#;
    assert_eq!(bench.call(&ana, (WRITES, body)).0, 400);
    bench.connects(&ana);
    assert_eq!(bench.author(&ana), HERS);
}

#[test]
fn the_author_is_written_put_back_and_never_told_to_the_audit() {
    let bench = bench("signing-route");
    let ana = person("ana", Role::Operator);
    bench.connects(&ana);
    let home = bench.folder.0.join("home");
    let signs = |told: &Value| {
        let author = told.get("author").unwrap();
        format!("{} <{}>", text(author, "name"), text(author, "email"))
    };
    let (status, told) = bench.call(&ana, ("GET /api/github", ""));
    assert_eq!((status, signs(&told).as_str()), (200, HERS));
    let kept = format!(
        r#"{{"name":" Ana Lima ","email":"{}"}}"#,
        "7+ana@users.noreply.github.com"
    );
    let (_, told) = bench.call(&ana, (WRITES, &kept));
    assert_eq!(
        signs(&told),
        "Ana Lima <7+ana@users.noreply.github.com>",
        "{}",
        told.to_json()
    );
    let owner = Owner::from(&ana);
    assert_eq!(own(&home, &owner).unwrap().name, "Ana Lima");
    let file = hub::folder(&home, &owner).join("author.json");
    let written = fs::read_to_string(&file).unwrap();
    assert_eq!(written, r#"{"name":"Ana Lima","email":"","account":"7"}"#);
    let long = format!(r#"{{"name":"{}","email":""}}"#, "a".repeat(65));
    for wrong in [
        r#"{"name":"Ana <x>","email":""}"#,
        r#"{"name":"Ana\nLima","email":""}"#,
        r#"{"name":"Ana","email":"nowhere"}"#,
        &long,
    ] {
        assert_eq!(bench.call(&ana, (WRITES, wrong)).0, 400, "{wrong}");
    }
    assert_eq!(bench.author(&ana), signs(&told));
    let (_, told) = bench.call(&ana, (WRITES, r#"{"name":"","email":""}"#));
    assert_eq!(signs(&told), HERS);
    assert!(!file.exists());
    let acts = bench.folder.read("acts");
    assert!(acts.contains("ana github author"), "{acts}");
    assert!(!acts.contains("Lima") && !acts.contains("noreply"));
}

#[test]
fn what_was_written_goes_away_with_the_github_it_was_written_for() {
    let bench = bench("signing-leaves");
    let ana = person("ana", Role::Operator);
    bench.connects(&ana);
    let body = r#"{"name":"Ana Lima","email":"ana@example.com"}"#;
    assert_eq!(bench.call(&ana, (WRITES, body)).0, 200);
    let (status, told) = bench.call(&ana, ("DELETE /api/github", ""));
    assert_eq!(status, 200);
    assert_eq!(told.get("author"), Some(&Value::Null));
    bench.connects(&ana);
    assert_eq!(bench.author(&ana), HERS);
}

#[test]
fn a_github_that_left_the_server_signs_nothing_and_lets_nobody_write() {
    let bench = bench("signing-left");
    let owner = person("root", Role::Owner);
    let body = r#"{"name":"Root","email":"root@example.com"}"#;
    for (at, why) in ["run gh auth login", "gh: Bad credentials (HTTP 401)"]
        .iter()
        .enumerate()
    {
        bench.folder.write("server.json", SERVER);
        assert_eq!(bench.call(&owner, (WRITES, body)).0, 200);
        assert_eq!(bench.author(&owner), "Root <root@example.com>");
        fs::remove_file(bench.folder.0.join("server.json")).unwrap();
        bench.folder.write("why", why);
        if at == 1 {
            bench.folder.write("token", "");
        }
        assert_eq!(bench.call(&owner, (WRITES, body)).0, 400, "{why}");
        assert_eq!(bench.author(&owner), sys::brand::coauthor(), "{why}");
    }
}

#[test]
fn a_network_that_fails_keeps_the_github_that_was_known() {
    let bench = bench("signing-network");
    let owner = person("root", Role::Owner);
    bench.folder.write("server.json", SERVER);
    let boss = "Boss <1+boss@users.noreply.github.com>";
    assert_eq!(bench.author(&owner), boss);
    fs::remove_file(bench.folder.0.join("server.json")).unwrap();
    bench.folder.write("token", "");
    bench
        .folder
        .write("why", "error connecting to api.github.com");
    let (_, told) = bench.call(&owner, ("GET /api/github", ""));
    assert_eq!(text(&told, "login"), "boss");
    assert_eq!(bench.author(&owner), boss);
}

#[test]
fn what_was_written_waits_for_the_account_to_be_known_after_a_restart() {
    let bench = bench("signing-restart");
    let owner = person("root", Role::Owner);
    let at = hub::folder(&bench.folder.0.join("home"), &Owner::from(&owner));
    fs::create_dir_all(&at).unwrap();
    let kept = r#"{"name":"Root","email":"root@example.com","account":"1"}"#;
    fs::write(at.join("author.json"), kept).unwrap();
    bench.folder.write("token", "");
    bench
        .folder
        .write("why", "error connecting to api.github.com");
    assert_eq!(bench.author(&owner), sys::brand::coauthor());
    bench.folder.write("server.json", SERVER);
    bench.call(&owner, ("GET /api/github", ""));
    assert_eq!(bench.author(&owner), "Root <root@example.com>");
}

#[test]
fn another_github_on_the_server_never_signs_with_what_was_written_for_the_first() {
    let bench = bench("signing-switched");
    let owner = person("root", Role::Owner);
    bench.folder.write("server.json", SERVER);
    let body = r#"{"name":"Root","email":"root@example.com"}"#;
    assert_eq!(bench.call(&owner, (WRITES, body)).0, 200);
    bench.folder.write("server.json", ANA);
    let (_, told) = bench.call(&owner, ("GET /api/github", ""));
    assert_eq!(text(told.get("author").unwrap(), "name"), "Ana");
    assert_eq!(bench.author(&owner), HERS);
}

#[test]
fn a_server_without_github_is_asked_again_only_after_a_while() {
    let bench = bench("signing-asked");
    let owner = person("root", Role::Owner);
    let asked = || {
        let log = bench.folder.read("log");
        log.lines().filter(|line| *line == "gh api user").count()
    };
    for _ in 0..3 {
        assert_eq!(bench.author(&owner), sys::brand::coauthor());
    }
    assert_eq!(asked(), 1);
    bench.folder.write("server.json", SERVER);
    let flow = &bench.board.flow;
    let server = &flow.delivery.server;
    let found = server.found_within(&flow.programs, Duration::ZERO);
    assert!(matches!(found, Account::In(_)));
    assert_eq!(asked(), 2);
    assert_eq!(
        bench.author(&owner),
        "Boss <1+boss@users.noreply.github.com>"
    );
}

#[test]
fn whoever_runs_the_server_writes_an_author_over_its_github() {
    let bench = bench("signing-owner");
    let owner = person("root", Role::Owner);
    let body = r#"{"name":"Root","email":"root@example.com"}"#;
    assert_eq!(bench.call(&owner, (WRITES, body)).0, 400);
    bench.folder.write("server.json", SERVER);
    let (status, told) = bench.call(&owner, (WRITES, body));
    assert_eq!((status, text(&told, "login")), (200, "boss"));
    assert_eq!(bench.author(&owner), "Root <root@example.com>");
    let log = bench.folder.read("log");
    let asked = log.lines().filter(|line| *line == "gh api user");
    assert_eq!(asked.count(), 2, "once for each of the two calls");
}
