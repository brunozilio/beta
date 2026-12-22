use crate::door::Door;
use crate::site::{Site, serve};
use access::{Identity, Passkey, Passkeys, Principal, Role};
use httpd::Server;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::{Arc, Mutex};

mod given;

const HOST: &str = "agents.acme.com";

#[derive(Default)]
struct People {
    held: Mutex<Vec<(String, Passkey)>>,
}

fn named(name: &str) -> Principal {
    let id = if name == "cia" { "sso:cia" } else { name };
    Principal {
        id: id.to_string(),
        name: name.to_string(),
        role: Role::Viewer,
    }
}

impl Identity for People {
    fn identify(&self, credential: &str) -> Option<Principal> {
        if let Some(id) = credential.strip_prefix("passkey:") {
            return self.find(id).map(|(name, _)| named(&name));
        }
        ["ana", "bia", "cia"]
            .contains(&credential)
            .then(|| named(credential))
    }

    fn signed(&self, name: &str, password: &str) -> Option<String> {
        (password == "right").then(|| name.to_string())
    }

    fn mark(&self, credential: &str) -> Option<String> {
        self.identify(credential)
            .map(|_| format!("mark of {credential}"))
    }

    fn marked(&self, mark: &str) -> Option<Principal> {
        self.identify(mark.strip_prefix("mark of ")?)
    }
}

impl Passkeys for People {
    fn handle(&self, person: &str) -> Option<Vec<u8>> {
        Some(person.as_bytes().to_vec())
    }

    fn of(&self, person: &str) -> Vec<Passkey> {
        let held = self.held.lock().unwrap();
        let theirs = held.iter().filter(|(name, _)| name == person);
        theirs.map(|(_, passkey)| passkey.clone()).collect()
    }

    fn keep(&self, person: &str, passkey: Passkey) -> Result<(), String> {
        if self.find(&passkey.id).is_some() {
            return Err("taken".to_string());
        }
        self.held
            .lock()
            .unwrap()
            .push((person.to_string(), passkey));
        Ok(())
    }

    fn forget(&self, person: &str, id: &str) -> Result<(), String> {
        let mut held = self.held.lock().unwrap();
        let before = held.len();
        held.retain(|(name, each)| name != person || each.id != id);
        (held.len() < before)
            .then_some(())
            .ok_or("gone".to_string())
    }

    fn find(&self, id: &str) -> Option<(String, Passkey)> {
        let held = self.held.lock().unwrap();
        held.iter().find(|(_, each)| each.id == id).cloned()
    }

    fn used(&self, id: &str, count: u32, at: u64) -> Result<String, String> {
        let mut held = self.held.lock().unwrap();
        let (_, found) = held
            .iter_mut()
            .find(|(_, each)| each.id == id)
            .ok_or("gone")?;
        if !found.goes_on(count) {
            return Err("copied".to_string());
        }
        (found.count, found.used) = (count, at);
        Ok(format!("passkey:{id}"))
    }
}

struct Told {
    server: Server,
    noted: Arc<Mutex<Vec<String>>>,
}

fn site() -> Told {
    let people = Arc::new(People::default());
    let noted = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&noted);
    let server = serve(Site {
        documents: None,
        calls: crate::Calls::default(),
        people: None,
        browsers: None,
        terminals: None,
        address: "127.0.0.1:0".to_string(),
        url: Some(format!("https://{HOST}")),
        door: Door::new(people.clone()).passkeys(people),
        private: false,
        sign_on: None,
        provisioned: None,
        noted: Box::new(move |who, what| {
            let who = who.map_or("", |who| who.name.as_str());
            kept.lock().unwrap().push(format!("{who} {what}"));
        }),
        board: None,
    });
    Told {
        server: server.unwrap(),
        noted,
    }
}

impl Told {
    fn sent(&self, head: &str, body: &str) -> String {
        let mut socket = TcpStream::connect(("127.0.0.1", self.server.port)).unwrap();
        let length = body.len();
        write!(socket, "{head}\r\nContent-Length: {length}\r\n\r\n{body}").unwrap();
        let mut answer = String::new();
        let _ = socket.read_to_string(&mut answer);
        answer
    }

    fn post(&self, path: &str, cookie: &str, body: &str) -> String {
        let head = format!(
            "POST {path} HTTP/1.1\r\nHost: {HOST}\r\nOrigin: https://{HOST}\r\nCookie: {cookie}"
        );
        self.sent(&head, body)
    }

    fn entered(&self, name: &str) -> String {
        let body = format!(r#"{{"name":"{name}","password":"right"}}"#);
        cookie(&self.post("/api/enter", "", &body), "entry")
    }

    fn account(&self, entry: &str) -> String {
        let head = format!("GET /api/account HTTP/1.1\r\nHost: {HOST}\r\nCookie: {entry}");
        self.sent(&head, "")
    }

    fn added(&self, entry: &str) -> String {
        let asked = self.post("/api/passkey/new", entry, r#"{"password":"right"}"#);
        let cookies = format!("{entry}; {}", cookie(&asked, "passkey"));
        self.post("/api/passkey/add", &cookies, &making())
    }

    fn recognized(&self, body: &str) -> String {
        let question = cookie(&self.post("/api/passkey/ask", "", ""), "passkey");
        self.post("/api/passkey/enter", &question, body)
    }
}

fn cookie(answer: &str, name: &str) -> String {
    let start = format!("Set-Cookie: {name}=");
    let line = answer.lines().find(|line| line.starts_with(&start));
    let line = line.unwrap_or_else(|| panic!("{answer}"));
    let pair = line["Set-Cookie: ".len()..].split(';').next();
    pair.unwrap().to_string()
}

fn making() -> String {
    let (client, attestation) = (given::CREATED_CLIENT, given::ATTESTATION);
    format!(r#"{{"client":"{client}","attestation":"{attestation}","name":"Mac"}}"#)
}

fn entering(data: &str, signature: &str, user: &str) -> String {
    let (id, client) = (given::ID, given::CLIENT);
    format!(
        r#"{{"id":"{id}","client":"{client}","data":"{data}","signature":"{signature}","user":"{user}"}}"#
    )
}

const USER: &str = "YW5h";

fn status(answer: &str) -> &str {
    &answer["HTTP/1.1 ".len()..][..3]
}

#[test]
fn a_passkey_is_added_with_the_password_and_then_opens_the_server_alone() {
    let site = site();
    let entry = site.entered("ana");
    let refused = site.post("/api/passkey/new", &entry, r#"{"password":"left"}"#);
    assert_eq!(status(&refused), "403");
    let asked = site.post("/api/passkey/new", &entry, r#"{"password":"right"}"#);
    assert!(asked.contains("Path=/api/passkey; HttpOnly; SameSite=Strict"));
    assert!(asked.contains("; Secure") && asked.contains(r#""rp":"agents.acme.com""#));
    assert_eq!(status(&site.added(&entry)), "200");
    assert_eq!(status(&site.added(&entry)), "409");
    assert!(site.account(&entry).contains(r#""name":"Mac""#));
    let opened = site.recognized(&entering(given::DATA, given::SIGNATURE, USER));
    assert_eq!(status(&opened), "200");
    let by_passkey = cookie(&opened, "entry");
    assert!(site.account(&by_passkey).contains(r#""name":"ana""#));
    let removing = format!(r#"{{"id":"{}","password":"right"}}"#, given::ID);
    assert_eq!(
        status(&site.post("/api/passkey/remove", &entry, &removing)),
        "200"
    );
    assert_eq!(status(&site.account(&by_passkey)), "401");
    assert_eq!(status(&site.account(&entry)), "200");
    let gone = site.recognized(&entering(given::LATER_DATA, given::LATER_SIGNATURE, USER));
    assert!(status(&gone) == "401" && gone.contains("unknown passkey"));
    let noted = site.noted.lock().unwrap().join(", ");
    for did in [
        "ana passkey added",
        "ana enter with a passkey",
        "ana passkey removed",
    ] {
        assert!(noted.contains(did), "{noted}");
    }
    site.server.stop();
}

#[test]
fn an_answer_is_taken_once_from_the_browser_that_asked_and_never_replayed() {
    let site = site();
    assert_eq!(status(&site.added(&site.entered("ana"))), "200");
    let right = entering(given::DATA, given::SIGNATURE, USER);
    assert_eq!(status(&site.post("/api/passkey/enter", "", &right)), "400");
    assert_eq!(
        status(&site.post("/api/passkey/enter", "passkey=guess", &right)),
        "400"
    );
    let question = cookie(&site.post("/api/passkey/ask", "", ""), "passkey");
    assert_eq!(
        status(&site.post("/api/passkey/enter", &question, &right)),
        "200"
    );
    assert_eq!(
        status(&site.post("/api/passkey/enter", &question, &right)),
        "400"
    );
    assert_eq!(status(&site.recognized(&right)), "401");
    let later = |user: &str| entering(given::LATER_DATA, given::LATER_SIGNATURE, user);
    assert_eq!(status(&site.recognized(&later("YmlhYg"))), "401");
    assert_eq!(
        status(&site.recognized(&entering(given::LATER_DATA, given::SIGNATURE, USER))),
        "401"
    );
    assert_eq!(status(&site.recognized(&later(USER))), "200");
    site.server.stop();
}

#[test]
fn a_question_to_enter_or_to_someone_else_adds_nothing() {
    let site = site();
    let (ana, bia) = (site.entered("ana"), site.entered("bia"));
    let asked = site.post("/api/passkey/ask", "", "");
    let cookies = format!("{ana}; {}", cookie(&asked, "passkey"));
    assert_eq!(
        status(&site.post("/api/passkey/add", &cookies, &making())),
        "400"
    );
    let asked = site.post("/api/passkey/new", &ana, r#"{"password":"right"}"#);
    let cookies = format!("{bia}; {}", cookie(&asked, "passkey"));
    assert_eq!(
        status(&site.post("/api/passkey/add", &cookies, &making())),
        "400"
    );
    assert_eq!(
        status(&site.post("/api/passkey/new", "", r#"{"password":"right"}"#)),
        "401"
    );
    let company = site.entered("cia");
    assert_eq!(
        status(&site.post("/api/passkey/new", &company, r#"{"password":"right"}"#)),
        "403"
    );
    assert!(site.account(&company).contains(r#""passkeys":null"#));
    site.server.stop();
}

#[test]
fn passkeys_answer_only_the_server_s_own_page_at_an_address_they_can_use() {
    let site = site();
    let asked = |host: &str, origin: &str| {
        let head = format!("POST /api/passkey/ask HTTP/1.1\r\nHost: {host}\r\nOrigin: {origin}");
        site.sent(&head, "")
    };
    assert_eq!(status(&asked(HOST, "https://evil.example")), "403");
    assert_eq!(status(&asked("127.0.0.1", "http://127.0.0.1")), "400");
    let own = format!("localhost:{}", site.server.port);
    let local = asked(&own, &format!("http://{own}"));
    assert!(status(&local) == "200" && local.contains(r#""rp":"localhost""#));
    let another = format!("localhost:{}", site.server.port.wrapping_add(1));
    assert_eq!(
        status(&asked(&another, &format!("http://{another}"))),
        "400"
    );
    assert_eq!(status(&asked("localhost", "http://localhost")), "400");
    let get = format!("GET /api/passkey/ask HTTP/1.1\r\nHost: {HOST}");
    assert_eq!(status(&site.sent(&get, "")), "405");
    let page = format!("GET /own/account HTTP/1.1\r\nHost: {HOST}");
    assert!(site.sent(&page, "").contains("/own/account.js"));
    site.server.stop();
}
