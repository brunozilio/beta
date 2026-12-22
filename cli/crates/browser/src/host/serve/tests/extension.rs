use super::*;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::mpsc::{Sender, channel};

const ORIGIN: &str = "chrome-extension://abcdefghijklmnopabcdefghijklmnop";
const INSTALL: &[u8; 32] = b"the key this install was made of";
const OTHER: &[u8; 32] = b"a key some other install was mad";

pub(crate) struct Shell {
    child: Child,
    lines: BufReader<ChildStdout>,
    folder: PathBuf,
}

impl Shell {
    pub(crate) fn until(&mut self, state: &str) -> Vec<Value> {
        let mut seen = Vec::new();
        let mut line = String::new();
        while self.lines.read_line(&mut line).unwrap_or(0) > 0 {
            let said = json::parse(line.trim()).unwrap();
            let reached = text(&said, "state") == state;
            seen.push(said);
            if reached {
                return seen;
            }
            line.clear();
        }
        panic!("the extension never became {state}: {seen:?}");
    }
}

impl Drop for Shell {
    fn drop(&mut self) {
        drop(self.child.stdin.take());
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

pub(crate) fn node() -> bool {
    let version = Command::new("node").arg("--version").output();
    let version = version.map(|output| String::from_utf8_lossy(&output.stdout).into_owned());
    let major = version.ok().and_then(|version| {
        let digits = version.trim().trim_start_matches('v').split('.').next()?;
        digits.parse::<u32>().ok()
    });
    if major.is_some_and(|major| major >= 22) {
        return true;
    }
    eprintln!("skipped: running the extension needs node 22 or later on the PATH");
    false
}

fn extension(name: &str, port: u16, key: &[u8]) -> Shell {
    let folder =
        std::env::temp_dir().join(format!("browser-handshake-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    crate::extension::install(&folder, port, key).unwrap();
    launched(folder)
}

pub(crate) fn launched(folder: PathBuf) -> Shell {
    let script = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/src/host/serve/tests/extension.mjs"
    );
    let mut child = Command::new("node")
        .arg(script)
        .arg(&folder)
        .arg(ORIGIN)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let lines = BufReader::new(child.stdout.take().unwrap());
    Shell {
        child,
        lines,
        folder,
    }
}

fn states(seen: &[Value]) -> Vec<&str> {
    let states = seen.iter().map(|said| text(said, "state"));
    states.filter(|state| !state.is_empty()).collect()
}

fn split(hub: Hub, logic: &'static [u8], socket: &'static [u8]) -> Handler {
    Arc::new(
        move |request: &Request, responder: &mut Responder| match request.path.as_str() {
            LOGIC => serve_logic(logic, responder),
            _ => upgrade((&hub, &nowhere()), socket, request, responder),
        },
    )
}

fn impostor(heard: Sender<(Value, [u8; proof::NONCE])>) -> Handler {
    Arc::new(move |request: &Request, responder: &mut Responder| {
        if request.path == LOGIC {
            return serve_logic(INSTALL, responder);
        }
        let accept = ws::accept_key(request.header("sec-websocket-key").unwrap());
        let mut socket = responder.upgrade(&[
            ("Upgrade", "websocket"),
            ("Connection", "Upgrade"),
            ("Sec-WebSocket-Accept", accept.as_str()),
        ])?;
        let nonce = [7u8; proof::NONCE];
        let challenge = format!(
            r#"{{"type":"challenge","nonce":"{}"}}"#,
            base64::encode(&nonce)
        );
        ws::write_text(&mut socket, &challenge)?;
        let hello = json::parse(&ws::read_text(&mut socket)?.unwrap_or_default())?;
        let theirs = proof::nonce_of(text(&hello, "nonce")).unwrap_or([0u8; proof::NONCE]);
        let forged = proof::signed(&proof::socket_key(OTHER), "hub", &[&theirs, &nonce]);
        ws::write_text(
            &mut socket,
            &format!(r#"{{"type":"welcome","proof":"{forged}"}}"#),
        )?;
        ws::write_text(&mut socket, r#"{"type":"call","id":1,"tool":"navigate"}"#)?;
        let _ = heard.send((hello, nonce));
        let _ = ws::read_text(&mut socket);
        Ok(())
    })
}

#[test]
fn the_extension_as_installed_links_with_the_hub_and_answers_its_calls() {
    if !node() {
        return;
    }
    let hub = Hub::default();
    let server = httpd::serve(
        "127.0.0.1:0",
        4,
        handler(hub.clone(), INSTALL.to_vec(), nowhere()),
    )
    .unwrap();
    let mut shell = extension("linked", server.port, INSTALL);
    let seen = shell.until("connected");
    assert_eq!(states(&seen), ["connecting", "connected"]);
    let mut waited = 0;
    while hub.browsers().is_empty() && waited < 100 {
        thread::sleep(Duration::from_millis(20));
        waited += 1;
    }
    let browsers = hub.browsers();
    assert_eq!(browsers.len(), 1);
    assert_eq!(browsers[0].name, "Chrome on Mac");
    assert_eq!(browsers[0].platform, "mac");
    assert_eq!(browsers[0].version, env!("CARGO_PKG_VERSION"));
    assert_eq!(browsers[0].device_id.len(), 36);
    let call = object(vec![("type", string("call")), ("tool", string("navigate"))]);
    assert_eq!(
        hub.call(&browsers[0].device_id, call, Duration::from_secs(10)),
        Ok(string("ran navigate"))
    );
    drop(shell);
    server.stop();
}

#[test]
fn the_extension_of_another_install_never_links() {
    if !node() {
        return;
    }
    let hub = Hub::default();
    let whole = handler(hub.clone(), OTHER.to_vec(), nowhere());
    let socket_only = split(hub.clone(), INSTALL, OTHER);
    let logic_only = split(hub.clone(), OTHER, INSTALL);
    let hubs = [
        ("stranger", whole),
        ("half", socket_only),
        ("unsigned", logic_only),
    ];
    for (name, handler) in hubs {
        let server = httpd::serve("127.0.0.1:0", 4, handler).unwrap();
        let mut shell = extension(name, server.port, INSTALL);
        let seen = shell.until("disconnected");
        assert_eq!(states(&seen), ["connecting", "disconnected"], "{name}");
        assert!(hub.browsers().is_empty(), "{name}");
        drop(shell);
        server.stop();
    }
}

#[test]
fn the_extension_obeys_no_hub_that_cannot_prove_the_key_back() {
    if !node() {
        return;
    }
    let (heard, hellos) = channel();
    let server = httpd::serve("127.0.0.1:0", 4, impostor(heard)).unwrap();
    let mut shell = extension("impostor", server.port, INSTALL);
    let seen = shell.until("disconnected");
    assert_eq!(states(&seen), ["connecting", "disconnected"]);
    let relayed = seen.iter().any(|said| text(said, "sandbox") == "server");
    assert!(!relayed, "{seen:?}");
    let (hello, nonce) = hellos.recv_timeout(Duration::from_secs(5)).unwrap();
    let real = proof::socket_key(INSTALL);
    assert!(socket::welcome(&real, &nonce, &hello).is_some());
    assert!(socket::welcome(&proof::socket_key(OTHER), &nonce, &hello).is_none());
    drop(shell);
    server.stop();
}
