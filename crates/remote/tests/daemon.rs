#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpStream;
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};
    use std::thread;
    use std::time::{Duration, Instant};

    use remote::daemon::{self, Daemon};
    use remote::{Joining, Link, Origin, Status, files};

    fn scratch(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("remote-e2e-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        path
    }

    fn until<T>(mut ready: impl FnMut() -> Option<T>) -> T {
        let start = Instant::now();
        loop {
            if let Some(found) = ready() {
                return found;
            }
            assert!(start.elapsed() < Duration::from_secs(5), "timed out");
            thread::sleep(Duration::from_millis(20));
        }
    }

    fn start_daemon(
        home: &Path,
        launched: Arc<Mutex<Vec<(String, String)>>>,
    ) -> thread::JoinHandle<()> {
        let home = home.to_path_buf();
        thread::spawn(move || {
            let launch: daemon::Launch = Arc::new(move |start: &daemon::Start| {
                launched
                    .lock()
                    .unwrap()
                    .push((start.workspace.to_string(), start.ticket.to_string()));
                Ok(())
            });
            daemon::run(Daemon {
                home: &home,
                phone_address: "127.0.0.1:0",
                agent_address: "127.0.0.1:0",
                computer: "Test Mac",
                launch,
                built: 7,
            })
            .unwrap();
        })
    }

    struct Phone {
        socket: TcpStream,
    }

    impl Phone {
        fn connect(port: u16, key: &str) -> Result<Phone, String> {
            let mut socket = TcpStream::connect(("127.0.0.1", port)).unwrap();
            write!(
                socket,
                "GET /remote?key={key} HTTP/1.1\r\nHost: x\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n"
            )
            .unwrap();
            let mut reader = BufReader::new(socket.try_clone().unwrap());
            let mut status = String::new();
            reader.read_line(&mut status).unwrap();
            if !status.contains("101") {
                return Err(status);
            }
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if line.trim().is_empty() {
                    break;
                }
            }
            Ok(Phone { socket })
        }

        fn send(&mut self, text: &str) {
            ws::write_text(&mut self.socket, text).unwrap();
        }

        fn next(&mut self, kind: &str) -> json::Value {
            loop {
                let text = ws::read_text(&mut self.socket).unwrap().unwrap();
                let value = json::parse(&text).unwrap();
                if value.get("type").and_then(json::Value::as_str) == Some(kind) {
                    return value;
                }
            }
        }
    }

    fn start_from_phone(phone: &mut Phone, home: &Path, launched: &Mutex<Vec<(String, String)>>) {
        let folder = std::env::temp_dir().display().to_string();
        phone.send(&format!(r#"{{"type":"start","workspace":"{folder}"}}"#));
        let (workspace, ticket) = until(|| launched.lock().unwrap().first().cloned());
        assert_eq!(workspace, folder);
        let started = Link::default();
        let joining = Joining {
            home,
            session: "s2",
            origin: Origin::Phone,
            ticket: Some(&ticket),
        };
        started.connect(&joining, Status::default()).unwrap();
        let opened = phone.next("started");
        assert_eq!(
            opened.get("session").and_then(json::Value::as_str),
            Some("s2")
        );
        phone.send(r#"{"type":"end","session":"s2"}"#);
        until(|| started.ended().then_some(()));
    }

    fn watched(link: &Link) -> Arc<Mutex<Vec<remote::Phone>>> {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&seen);
        link.watch(Arc::new(move |event| kept.lock().unwrap().push(event)));
        seen
    }

    fn drive(phone: &mut Phone, link: &Link, seen: &Arc<Mutex<Vec<remote::Phone>>>) {
        phone.send(r#"{"type":"open","session":"s1","columns":52,"rows":38}"#);
        let joined = until(|| seen.lock().unwrap().first().cloned());
        let remote::Phone::Joined {
            phone: id,
            columns,
            rows,
        } = joined
        else {
            panic!("expected a join, got {joined:?}");
        };
        assert_eq!((columns, rows), (52, 38));

        phone.send(r#"{"type":"keys","data":"/model\r"}"#);
        let typed = until(|| seen.lock().unwrap().get(1).cloned());
        assert_eq!(
            typed,
            remote::Phone::Typed {
                phone: id,
                keys: "/model\r".to_string()
            }
        );

        link.screen(id, "\u{1b}[1;1H\u{1b}[2K❯ ");
        let frame = phone.next("screen");
        assert_eq!(
            frame.get("session").and_then(json::Value::as_str),
            Some("s1")
        );
        assert_eq!(
            frame.get("data").and_then(json::Value::as_str),
            Some("\u{1b}[1;1H\u{1b}[2K❯ ")
        );
    }

    #[test]
    fn a_phone_drives_a_terminal_session_through_its_screen_and_starts_a_new_one() {
        let home = scratch("flow");
        let launched = Arc::new(Mutex::new(Vec::new()));
        let running = start_daemon(&home, Arc::clone(&launched));
        let ports = until(|| files::read_ports(&home));
        assert_eq!(ports.phone, 0);
        let key = files::key(&home).unwrap();
        assert!(remote::running(&home));
        assert_eq!(remote::built(&home), Some(7));
        let port = remote::phones(&home, true).unwrap();
        assert_eq!(remote::phones(&home, true).unwrap(), port);
        assert_eq!(
            files::read_ports(&home).map(|ports| ports.phone),
            Some(port)
        );
        assert!(Phone::connect(port, "0123456789abcdef0123456789abcdef").is_err());

        let link = Link::default();
        let seen = watched(&link);
        let status = Status {
            title: "Fix login".into(),
            workspace: "/work/app".into(),
            model: "opus".into(),
            ..Status::default()
        };
        let joining = Joining {
            home: &home,
            session: "s1",
            origin: Origin::Terminal,
            ticket: None,
        };
        link.connect(&joining, status).unwrap();

        let mut phone = Phone::connect(port, &key).unwrap();
        let listed = until(|| {
            let listing = phone.next("sessions");
            let sessions = listing.get("sessions")?.as_array()?.to_vec();
            (!sessions.is_empty()).then_some(sessions)
        });
        assert_eq!(
            listed[0].get("title").and_then(json::Value::as_str),
            Some("Fix login")
        );

        drive(&mut phone, &link, &seen);

        start_from_phone(&mut phone, &home, &launched);

        assert_eq!(remote::phones(&home, false).unwrap(), 0);
        until(|| {
            TcpStream::connect(("127.0.0.1", port))
                .is_err()
                .then_some(())
        });
        assert_eq!(files::read_ports(&home).map(|ports| ports.phone), Some(0));
        assert!(remote::running(&home));

        remote::stop(&home).unwrap();
        running.join().unwrap();
        assert!(files::read_ports(&home).is_none());
        until(|| (!link.linked()).then_some(()));
    }

    #[test]
    fn a_terminal_views_a_session_without_pairing_and_keeps_it_when_phones_go_off() {
        let home = scratch("viewer");
        let running = start_daemon(&home, Arc::new(Mutex::new(Vec::new())));
        until(|| files::read_ports(&home));
        let link = Link::default();
        let seen = watched(&link);
        let joining = Joining {
            home: &home,
            session: "s1",
            origin: Origin::Phone,
            ticket: None,
        };
        let status = Status {
            title: "API errors".into(),
            ..Status::default()
        };
        link.connect(&joining, status).unwrap();
        let mut viewer = remote::Viewer::connect(&home).unwrap();
        let listed = until(|| {
            let listed = viewer.sessions().ok()?;
            (!listed.is_empty()).then_some(listed)
        });
        assert_eq!(listed[0].title, "API errors");
        assert!(!files::paired(&home));
        viewer.open("s1", (80, 24)).unwrap();
        let joined = until(|| seen.lock().unwrap().first().cloned());
        let remote::Phone::Joined {
            phone,
            columns,
            rows,
        } = joined
        else {
            panic!("expected a join, got {joined:?}");
        };
        assert_eq!((columns, rows), (80, 24));
        remote::phones(&home, true).unwrap();
        remote::phones(&home, false).unwrap();
        viewer.keys("hi").unwrap();
        until(|| {
            let typed =
                seen.lock().unwrap().iter().any(
                    |event| matches!(event, remote::Phone::Typed { keys, .. } if keys == "hi"),
                );
            typed.then_some(())
        });
        link.screen(phone, "frame");
        let shown = until(|| match viewer.next(Duration::from_millis(100)) {
            remote::Seen::Screen(data) => Some(data),
            _ => None,
        });
        assert_eq!(shown, "frame");
        remote::stop(&home).unwrap();
        running.join().unwrap();
    }
}
