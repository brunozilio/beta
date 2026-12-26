use builtin::signin::Signins;
use builtin::store::{JsonVault, Personal};
use harness::{Host, Lent, Parts, Session};
use json::Value;
use sdk::Platform;
use sdk::ports::{Chunks, Files, Head, Headers, Http, Reply, Vault};
use std::path::PathBuf;
use std::sync::{Barrier, Mutex};
use std::thread;
use std::time::Duration;
use testkit::{Bench, Memory, Screen};

const ANSWER: &str = concat!(
    "event: message_start\ndata: {\"type\":\"message_start\",\"message\":{\"usage\":{\"input_tokens\":1}}}\n\n",
    "event: content_block_start\ndata: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}\n\n",
    "event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"ok\"}}\n\n",
    "event: content_block_stop\ndata: {\"type\":\"content_block_stop\",\"index\":0}\n\n",
    "event: message_delta\ndata: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\"},\"usage\":{\"output_tokens\":1}}\n\n",
    "event: message_stop\ndata: {\"type\":\"message_stop\"}\n\n",
);
const REVOKED: &str = r#"{"type":"error","error":{"type":"authentication_error","message":"OAuth access token has been revoked."}}"#;
const MODELS: &str =
    r#"{"data":[{"id":"claude-opus-5-5","display_name":"Opus"}],"has_more":false}"#;
const KEPT: &str =
    r#"{"provider:claude":{"auth":{"access_token":"access-0","refresh_token":"refresh-0"}}}"#;
const LISTED: &str = r#"{"model":"claude:claude-opus-5-5","providers":{"claude":{}}}"#;

struct Rotating {
    valid: Mutex<usize>,
    asked: Mutex<usize>,
    lists: bool,
    turn: Duration,
}

impl Rotating {
    fn new(lists: bool) -> Rotating {
        Rotating {
            valid: Mutex::new(1),
            asked: Mutex::new(0),
            lists,
            turn: Duration::from_millis(400),
        }
    }

    fn allowed(&self, headers: &Headers) -> bool {
        let wanted = format!("Bearer access-{}", *self.valid.lock().unwrap());
        headers.iter().any(|(_, value)| *value == wanted)
    }

    fn renewals(&self) -> usize {
        *self.asked.lock().unwrap()
    }
}

impl Http for Rotating {
    fn post(&self, _url: &str, _headers: &Headers, body: &str) -> Result<Reply, String> {
        let given = json::parse(body).unwrap();
        let given = given.get("refresh_token").and_then(Value::as_str).unwrap();
        *self.asked.lock().unwrap() += 1;
        thread::sleep(Duration::from_millis(100));
        let mut valid = self.valid.lock().unwrap();
        if given != format!("refresh-{}", *valid - 1) {
            let body = format!(
                r#"{{"error":"invalid_grant","error_description":"{given} was already used"}}"#
            );
            return Ok(Reply { status: 400, body });
        }
        *valid += 1;
        let body = format!(
            r#"{{"access_token":"access-{0}","refresh_token":"refresh-{1}","expires_in":3600}}"#,
            *valid,
            *valid - 1
        );
        Ok(Reply { status: 200, body })
    }

    fn get(&self, _url: &str, headers: &Headers) -> Result<Reply, String> {
        let (status, body) = match (self.lists, self.allowed(headers)) {
            (false, _) => (500, "down"),
            (true, true) => (200, MODELS),
            (true, false) => (401, REVOKED),
        };
        Ok(Reply {
            status,
            body: body.to_string(),
        })
    }

    fn stream(
        &self,
        _url: &str,
        headers: &Headers,
        _body: &str,
        chunks: Chunks,
    ) -> Result<Head, String> {
        let allowed = self.allowed(headers);
        let head = Head {
            status: if allowed { 200 } else { 401 },
            headers: Vec::new(),
        };
        let told = if allowed { ANSWER } else { REVOKED };
        chunks(&head, told.as_bytes());
        if allowed {
            thread::sleep(self.turn);
        }
        Ok(head)
    }
}

struct Home(PathBuf);

impl Home {
    fn new(name: &str) -> Home {
        let path = std::env::temp_dir().join(format!("renewing-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        let home = Home(path);
        home.files().write(&home.at("grants.json"), KEPT).unwrap();
        home
    }

    fn files(&self) -> local::files::Files {
        local::files::Files
    }

    fn at(&self, name: &str) -> String {
        self.0.join(name).to_string_lossy().into_owned()
    }

    fn vault<'a>(&self, files: &'a dyn Files) -> JsonVault<'a> {
        JsonVault {
            files,
            home: self.0.to_string_lossy().into_owned(),
        }
    }

    fn kept(&self) -> String {
        self.files().read(&self.at("grants.json")).unwrap()
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn asked(http: &Rotating, vault: &dyn Vault, ready: &Barrier) -> (Result<String, String>, Screen) {
    let (bench, memory, screen) = (Bench::default(), Memory::default(), Screen::default());
    let config = json::parse(LISTED).ok();
    let host = Host {
        config: config.clone(),
        front: &screen,
        http,
        clock: &bench,
        random: &bench,
        tracer: None,
        platform: Platform {
            os: "macos".to_string(),
            arch: "aarch64".to_string(),
        },
        root: "/work".to_string(),
        lent: Lent {
            files: &memory,
            shell: &memory,
            vault,
            browser: &bench,
            callback: &bench,
        },
    };
    let said = {
        let signins = Signins::load(config.as_ref(), vault, &memory).unwrap();
        let parts = Parts {
            providers: signins
                .instances(vec![std::sync::Arc::new(providers::claude::Claude)])
                .unwrap(),
            agents: builtin::agents::all(),
            tools: Vec::new(),
            skills: Vec::new(),
            models: None,
            agent_options: Vec::new(),
            agent_about: None,
            hooks: Vec::new(),
        };
        let mut session = Session::open(parts, &host).unwrap();
        ready.wait();
        let sent = session.send("hi", None);
        sent.map(|outcome| outcome.text)
            .map_err(|refusal| refusal.message)
    };
    (said, screen)
}

fn together(http: &Rotating, vaults: Vec<Box<dyn Vault + '_>>) {
    let ready = Barrier::new(vaults.len());
    let ready = &ready;
    thread::scope(|scope| {
        let asking = |vault: Box<dyn Vault + '_>| {
            let (said, screen) = asked(http, vault.as_ref(), ready);
            let told = format!("{said:?} {:?}", screen.notes());
            (said, told)
        };
        let all: Vec<_> = vaults
            .into_iter()
            .map(|vault| scope.spawn(move || asking(vault)))
            .collect();
        for each in all {
            let (said, told) = each.join().unwrap();
            assert_eq!(said.as_deref(), Ok("ok"), "{told}");
            assert!(!told.contains("access-") && !told.contains("refresh-"));
        }
    });
}

#[test]
fn many_programs_with_one_expired_sign_in_renew_it_once_and_all_go_on() {
    for lists in [true, false] {
        let home = Home::new(&format!("many-{lists}"));
        let http = Rotating::new(lists);
        let files = home.files();
        let vaults = (0..8).map(|_| Box::new(home.vault(&files)) as Box<dyn Vault>);
        together(&http, vaults.collect());
        assert_eq!(http.renewals(), 1);
        assert!(home.kept().contains("access-2") && home.kept().contains("refresh-1"));
    }
}

#[test]
fn a_person_s_task_and_the_server_renew_the_account_it_lends_once_and_where_it_lives() {
    let home = Home::new("lent");
    let http = Rotating::new(false);
    let files = home.files();
    let person = Personal {
        id: "ana".to_string(),
        folder: home.at("ana"),
        tools: true,
        shared: true,
        manages: false,
        ..Personal::default()
    };
    let root = home.0.to_string_lossy().into_owned();
    let mut vaults: Vec<Box<dyn Vault>> = Vec::new();
    for _ in 0..3 {
        vaults.push(Box::new(home.vault(&files)));
        vaults.push(Box::new(person.vault(&files, &root)));
    }
    together(&http, vaults);
    assert_eq!(http.renewals(), 1);
    assert!(home.kept().contains("access-2"));
    assert!(!files.exists(&home.at("ana/grants.json")));
}
