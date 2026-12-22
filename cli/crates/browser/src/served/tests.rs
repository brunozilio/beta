use super::*;
use crate::host::Link;
use crate::host::serve::tests::extension::{Shell, launched, node};
use crate::value::text;
use httpd::Server;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const PATH: &str = "/api/browser/ana";

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("browser-served-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

fn site(home: &Home) -> Server {
    let home = home.clone();
    let handler = move |request: &Request, responder: &mut Responder| {
        let path = request.path.strip_prefix("/api/browser/ana/");
        relay(&home, path.unwrap_or_default(), request, responder)
    };
    httpd::serve("127.0.0.1:0", 2, Arc::new(handler)).unwrap()
}

fn unpacked(archive: &[u8], folder: &Path) {
    let mut rest = archive;
    while rest.starts_with(b"PK\x03\x04") {
        let size = u32::from_le_bytes(rest[18..22].try_into().unwrap()) as usize;
        let named = 30 + usize::from(rest[26]);
        let name = std::str::from_utf8(&rest[30..named]).unwrap();
        let target = folder.join(name.split_once('/').unwrap().1);
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(target, &rest[named..named + size]).unwrap();
        rest = &rest[named + size..];
    }
}

fn loaded(home: &Home, port: u16, folder: PathBuf) -> Shell {
    let origin = format!("http://127.0.0.1:{port}");
    unpacked(&packed(home, &origin, PATH).unwrap(), &folder);
    launched(folder)
}

fn status(port: u16, path: &str) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let asked = format!("GET {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n");
    stream.write_all(asked.as_bytes()).unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    answer.lines().next().unwrap_or_default().to_string()
}

#[test]
fn an_extension_downloaded_from_the_site_connects_to_its_person_s_own_hub() {
    if !node() {
        return;
    }
    let (ana, bia) = (temp("ana"), temp("bia"));
    let (home, other) = (Home::lent(&ana), Home::lent(&bia));
    let site = site(&home);
    packed(&other, "http://127.0.0.1", PATH).unwrap();
    let mut shell = loaded(&home, site.port, temp("ana-extension"));
    shell.until("connected");
    let there = seen(&home).unwrap();
    assert!(there.installed && !there.paused);
    assert_eq!(there.browsers.len(), 1);
    assert!(!there.browsers[0].outdated);
    assert!(seen(&other).unwrap().browsers.is_empty());
    let link = Link::Remote {
        port: home.port().unwrap(),
        key: Arc::new(home.secret().unwrap()),
    };
    assert_eq!(link.browsers(&AtomicBool::new(false)).unwrap().len(), 1);
    pause(&home, true).unwrap();
    let said = shell.until("disconnected");
    assert!(said.iter().all(|each| text(each, "state") != "connected"));
    assert!(seen(&home).unwrap().paused);
    drop(shell);
    site.stop();
    let _ = (fs::remove_dir_all(ana), fs::remove_dir_all(bia));
}

#[test]
fn a_path_without_the_person_s_address_reaches_nothing() {
    let folder = temp("address");
    let home = Home::lent(&folder);
    let site = site(&home);
    let logic = |tag: &str| status(site.port, &format!("{PATH}/{tag}/logic.js"));
    assert!(logic("x").contains("404"));
    assert!(home.kept_secret().is_none());
    packed(&home, "http://127.0.0.1", PATH).unwrap();
    let tag = proof::address(&home.secret().unwrap());
    assert!(logic(&tag).contains("200"));
    assert!(logic("x").contains("404"));
    assert!(status(site.port, &format!("{PATH}/{tag}/hub")).contains("404"));
    site.stop();
    let _ = fs::remove_dir_all(folder);
}

#[test]
fn a_home_without_an_extension_is_looked_at_without_making_one() {
    let folder = temp("untouched");
    assert_eq!(seen(&Home::lent(&folder)).unwrap(), Seen::default());
    assert!(!folder.exists());
}

#[test]
fn a_connected_app_gets_the_browser_tools_but_never_one_that_moves_files() {
    let read = |text: &str| json::parse(text).unwrap();
    assert!(super::offers("navigate") && !super::offers("file_upload"));
    assert!(
        super::offered()
            .iter()
            .all(|tool| tool.get("inputSchema").is_some())
    );
    assert!(super::files("computer", &read(r#"{"save_to_disk":true}"#)));
    let nested = r#"{"actions":[{"name":"file_upload","input":{"paths":["/etc/passwd"]}}]}"#;
    assert!(super::files("browser_batch", &read(nested)));
    assert!(!super::files("read_page", &read("{}")));
}
