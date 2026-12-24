use super::{dial, listen};
use crate::frames::{ENDED, INPUT, LOST, OUTPUT, read, send};
use crate::hub::Hub;
use crate::spec::tests::spec;
use crate::testing::Folder;
use crate::value::{object, string, text};
use json::Value;
use std::net::TcpStream;

fn joined(hub: &Hub) -> impl Fn() -> Value + '_ {
    let asked = object(vec![("id", string("w")), ("boot", string("b"))]);
    move || hub.answer("next", ("l", &asked), &[]).1
}

#[test]
fn a_command_dialled_here_reaches_the_worker_and_ends_with_its_status() {
    let (folder, hub) = (Folder::new("relay"), Hub::default());
    listen(&hub, &folder.0).unwrap();
    let mut early = dial(&folder.0, "w", &spec()).unwrap();
    assert_eq!(read(&mut early).unwrap().0, LOST);
    hub.answer("in", ("l", &Value::Null), &[]);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            let next = joined(&hub);
            let run = loop {
                let told = next();
                let orders = told.get("orders").unwrap().as_array().unwrap();
                if let Some(first) = orders.first() {
                    break text(first.get("order").unwrap(), "run");
                }
            };
            let about =
                |name, number| object(vec![("run", string(&run)), (name, Value::Number(number))]);
            hub.answer("out", ("l", &about("from", 0.0)), b"hi");
            hub.answer("over", ("l", &about("status", 7.0)), &[]);
        });
        let mut socket = loop {
            if hub.online().is_empty() {
                std::thread::yield_now();
                continue;
            }
            break dial(&folder.0, "w", &spec()).unwrap();
        };
        let mut said = Vec::new();
        loop {
            match read(&mut socket).unwrap() {
                (OUTPUT, bytes) => said.extend(bytes),
                (ENDED, status) => {
                    assert_eq!(status, 7_i32.to_be_bytes());
                    break;
                }
                other => panic!("{other:?}"),
            }
        }
        assert_eq!(said, b"hi");
    });
}

#[test]
fn nobody_without_the_secret_is_answered() {
    let (folder, hub) = (Folder::new("secret"), Hub::default());
    listen(&hub, &folder.0).unwrap();
    let kept = std::fs::read_to_string(folder.0.join("remote/workers.json")).unwrap();
    let port = json::parse(&kept).unwrap();
    let port = port.get("port").and_then(Value::as_f64).unwrap() as u16;
    let mut socket = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let hello = object(vec![("secret", string("guess")), ("spec", spec().value())]);
    send(&mut socket, INPUT, hello.to_json().as_bytes()).unwrap();
    assert!(read(&mut socket).is_err());
}
