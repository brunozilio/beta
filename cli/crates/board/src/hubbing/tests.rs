use crate::card::Card;
use crate::hub;
use crate::machine::Programs;
use crate::owners::Owner;
use crate::testing::{Folk, Scratch, environment};
use crate::value::{object, string};
use crate::{Board, Opening};
use access::Role;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;

const GH: &str = r#"#!/bin/sh
[ "$*" = "auth git-credential get" ] && printf 'username=%s\npassword=signed\n' "${GH_CONFIG_DIR:-server}"
exit 0
"#;
const ID: &str = "0000000c-0000-4000-8000-000000000000";
const WANTED: &str = "protocol=https\nhost=github.com\n\n";

struct Ids;

impl sdk::ports::Random for Ids {
    fn token(&self, length: usize) -> String {
        "a".repeat(length)
    }

    fn uuid(&self) -> String {
        "0000000d-0000-4000-8000-000000000000".to_string()
    }
}

fn signed(folder: &Scratch) -> Vec<(String, String)> {
    folder.write("bin/gh", GH);
    folder.write("bin/agent", "#!/bin/sh\nexit 0\n");
    for name in ["bin/gh", "bin/agent"] {
        fs::set_permissions(folder.0.join(name), fs::Permissions::from_mode(0o755)).unwrap();
    }
    let mut environment = environment();
    let path = format!("{}/bin:{}", folder.text(), environment[0].1);
    environment.push(("PATH".to_string(), path));
    environment
}

fn opened(folder: &Scratch) -> Arc<Board> {
    Board::open(Opening {
        home: folder.0.join("home"),
        program: folder.0.join("bin/agent"),
        workspace: folder.0.clone(),
        environment: signed(folder),
        http: Arc::new(testkit::ScriptedHttp::default()),
        random: Arc::new(Ids),
        noted: Arc::new(|_, _, _| {}),
        people: Arc::new(Folk::with(&[("ana", Role::Owner), ("root", Role::Admin)])),
    })
    .unwrap()
}

fn owned(role: &str) -> Card {
    let owner = object(vec![("id", string("ana")), ("role", string(role))]);
    Card::blank(ID, vec![("owner", owner)])
}

fn filled(programs: &Programs, folder: &Scratch) -> String {
    let asked = ["git", "credential", "fill"];
    let ran = programs.run_with(&asked, &folder.0, (Some(WANTED), &[]));
    assert!(ran.ok, "{}", ran.err);
    ran.out
}

#[test]
fn git_signs_in_with_the_server_s_gh_when_the_owner_has_no_sign_in_of_their_own() {
    let folder = Scratch::new("serversigned");
    let board = opened(&folder);
    for card in [Card::blank(ID, Vec::new()), owned("owner"), owned("admin")] {
        let programs = board.flow.programs_for(&card).unwrap();
        let said = filled(&programs, &folder);
        assert!(said.contains("username=server\npassword=signed"), "{said}");
    }
    board.stop();
}

const FAILED: &str = "0000000e-0000-4000-8000-000000000000";

fn failed_of(board: &Board, id: &str) {
    let owner = object(vec![("id", string(id)), ("role", string("admin"))]);
    let failed = Card::blank(FAILED, vec![("owner", owner)]);
    board.flow.store.add(failed, true);
}

fn maintenance(kind: &str) -> Card {
    let fields = vec![("engineer", string(kind)), ("lender", string(FAILED))];
    Card::blank(ID, fields)
}

#[test]
fn a_maintenance_task_is_sent_with_the_sign_in_of_whose_task_failed_while_they_have_access() {
    for (id, kind, lends) in [
        ("ana", "fail:Edit:x", true),
        ("gone", "fail:Edit:x", false),
        ("ana", "", false),
    ] {
        let folder = Scratch::new("lentsigned");
        let board = opened(&folder);
        failed_of(&board, id);
        let owner = Owner::with(id, Role::Admin);
        let at = hub::folder(&folder.0.join("home"), &owner);
        fs::create_dir_all(&at).unwrap();
        fs::write(at.join("who.json"), r#"{"login":"x","id":1}"#).unwrap();
        let programs = board.flow.programs_for(&maintenance(kind)).unwrap();
        let server = filled(&programs, &folder).contains("username=server");
        assert_eq!(!server, lends, "{id} {kind}");
        board.stop();
    }
}

#[test]
fn a_maintenance_task_is_lent_only_what_its_lender_may_do_now() {
    let folder = Scratch::new("lentnow");
    let board = opened(&folder);
    let lent = || board.flow.lent_by(&maintenance("fail:Edit:x"));
    assert_eq!(lent(), None);
    failed_of(&board, "ana");
    assert_eq!(lent(), Some(Owner::with("ana", Role::Admin)));
    board.flow.people.assign("ana", Role::Operator).unwrap();
    assert_eq!(lent(), Some(Owner::with("ana", Role::Operator)));
    board.flow.people.assign("ana", Role::Viewer).unwrap();
    assert_eq!(lent(), None);
    board.stop();
}

#[test]
fn what_the_server_s_git_already_signs_in_with_comes_before_its_gh() {
    let folder = Scratch::new("ownhelper");
    let helper = "!printf 'username=kept\\npassword=kept\\n' #";
    let programs = Programs::new(signed(&folder));
    let programs = programs.configured(&[("credential.helper".to_string(), helper.to_string())]);
    let said = filled(&crate::hub::server(&programs), &folder);
    assert!(said.contains("username=kept"), "{said}");
}
