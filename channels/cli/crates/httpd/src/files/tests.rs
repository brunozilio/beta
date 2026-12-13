use crate::{Handler, Request, Responder, serve};
use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::sync::Arc;

fn site(name: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("httpd-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(base.join("site/assets")).unwrap();
    fs::write(base.join("site/index.html"), "<p>home</p>").unwrap();
    fs::write(base.join("site/assets/app.js"), "let a = 1").unwrap();
    fs::write(base.join("secret.txt"), "keep out").unwrap();
    base
}

fn get(root: PathBuf, path: &str) -> String {
    let handler: Handler = Arc::new(move |request: &Request, responder: &mut Responder| {
        super::serve(&root, &request.path, responder)
    });
    let server = serve("127.0.0.1:0", 1, handler).unwrap();
    let mut socket = TcpStream::connect(("127.0.0.1", server.port)).unwrap();
    write!(socket, "GET {path} HTTP/1.1\r\n\r\n").unwrap();
    let mut reply = String::new();
    socket.read_to_string(&mut reply).unwrap();
    server.stop();
    reply
}

#[test]
fn serves_a_file_with_its_type_and_cache_rule() {
    let base = site("file");
    let reply = get(base.join("site"), "/assets/app.js");
    assert!(reply.starts_with("HTTP/1.1 200 OK\r\n"));
    assert!(reply.contains("Content-Type: text/javascript; charset=utf-8\r\n"));
    assert!(reply.contains("immutable"));
    assert!(reply.ends_with("let a = 1"));
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn falls_back_to_the_index_for_app_routes() {
    let base = site("index");
    let reply = get(base.join("site"), "/settings/people");
    assert!(reply.contains("Cache-Control: no-cache\r\n"));
    assert!(reply.ends_with("<p>home</p>"));
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn never_leaves_the_root() {
    let base = site("escape");
    std::os::unix::fs::symlink(base.join("secret.txt"), base.join("site/link.txt")).unwrap();
    for path in [
        "/../secret.txt",
        "/%2e%2e/secret.txt",
        "/link.txt",
        "/assets/../../secret.txt",
    ] {
        let reply = get(base.join("site"), path);
        assert!(reply.ends_with("<p>home</p>"), "{path} leaked: {reply}");
    }
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn answers_404_when_the_root_has_no_index() {
    let base = site("empty");
    fs::remove_file(base.join("site/index.html")).unwrap();
    let reply = get(base.join("site"), "/missing");
    assert!(reply.starts_with("HTTP/1.1 404 Not Found\r\n"));
    fs::remove_dir_all(base).unwrap();
}
