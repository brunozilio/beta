#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpStream;
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};
    use std::thread;
    use std::time::{Duration, Instant};

    use remote::daemon::{self, Daemon};
    use remote::roles::Role;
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
                Ok(None)
            });
            let gateway: daemon::Gateway = Arc::new(|agent: Option<u16>| match agent {
                Some(_) => Ok(PHONE_PORT),
                None => Ok(0),
            });
            let events: daemon::Events =
                Arc::new(
                    |delivery: &daemon::Delivery| match delivery.token.as_str() {
                        "good" => Ok(()),
                        _ => Err(daemon::Refused {
                            status: 404,
                            text: "no such webhook".to_string(),
                        }),
                    },
                );
            daemon::run(Daemon {
                home: &home,
                agent_address: "127.0.0.1:0",
                computer: "Test Mac",
                identity: Arc::new(remote::people::Keyed { home: home.clone() }),
                team: daemon::Team::default(),
                launch,
                built: 7,
                gateway,
                events,
                pages: Arc::new(NoPages),
                web: Arc::new(NoWeb),
                begin: Box::new(|_| {}),
                busy: Arc::new(|| false),
                working: Arc::new(|| 2),
                idle: Duration::from_secs(60),
            })
            .unwrap();
        })
    }

    struct NoWeb;

    impl daemon::Web for NoWeb {
        fn open(&self) -> Result<String, String> {
            Ok("http://127.0.0.1:2/#code=x".to_string())
        }

        fn close(&self) {}

        fn running(&self) -> Option<String> {
            Some("http://127.0.0.1:2".to_string())
        }
    }

    struct NoPages;

    impl daemon::Pages for NoPages {
        fn open(&self, page: &remote::Page) -> Result<String, String> {
            match page.plugin {
                "flow" => Ok(format!("{} {}", page.workspace, page.environment.len())),
                other => Err(format!("no {other}")),
            }
        }

        fn close(&self, plugin: &str) -> Result<bool, String> {
            Ok(plugin == "flow")
        }

        fn close_all(&self) {}

        fn running(&self) -> Vec<String> {
            vec!["http://127.0.0.1:1".to_string()]
        }
    }

    fn seated() -> remote::Seat {
        remote::Seat {
            holds: true,
            echoes: false,
            speaks: false,
            thinks: false,
            level: "ansi256".to_string(),
            shade: "dark".to_string(),
        }
    }

    const PHONE_PORT: u16 = 47_999;

    struct Phone {
        socket: TcpStream,
        reader: BufReader<TcpStream>,
        pending: Option<json::Value>,
    }

    impl Phone {
        fn connect(home: &Path, key: &str) -> Result<Phone, String> {
            let agent = files::read_ports(home).unwrap().agent;
            let mut socket = TcpStream::connect(("127.0.0.1", agent)).unwrap();
            writeln!(socket, r#"{{"type":"phone","key":"{key}"}}"#).unwrap();
            let mut phone = Phone {
                reader: BufReader::new(socket.try_clone().unwrap()),
                socket,
                pending: None,
            };
            let first = phone.line();
            if first.get("type").and_then(json::Value::as_str) == Some("error") {
                return Err(first.to_json());
            }
            phone.pending = Some(first);
            Ok(phone)
        }

        fn line(&mut self) -> json::Value {
            if let Some(first) = self.pending.take() {
                return first;
            }
            let mut line = String::new();
            self.reader.read_line(&mut line).unwrap();
            json::parse(line.trim()).unwrap_or(json::Value::Null)
        }

        fn send(&mut self, text: &str) {
            writeln!(self.socket, "{text}").unwrap();
        }

        fn next(&mut self, kind: &str) -> json::Value {
            loop {
                let value = self.line();
                assert_ne!(value, json::Value::Null, "the daemon closed before {kind}");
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
            ..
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
        assert_eq!(port, PHONE_PORT);
        assert_eq!(remote::phones(&home, true).unwrap(), port);
        assert_eq!(
            files::read_ports(&home).map(|ports| ports.phone),
            Some(port)
        );
        assert!(Phone::connect(&home, "0123456789abcdef0123456789abcdef").is_err());
        assert!(!files::paired(&home));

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

        let mut phone = Phone::connect(&home, &key).unwrap();
        assert!(files::paired(&home));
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
        until(|| (phone.line() == json::Value::Null).then_some(()));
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
        viewer.open("s1", (80, 24), &seated()).unwrap();
        let joined = until(|| seen.lock().unwrap().first().cloned());
        let remote::Phone::Joined {
            phone,
            seat,
            columns,
            rows,
        } = joined
        else {
            panic!("expected a join, got {joined:?}");
        };
        assert_eq!((columns, rows), (80, 24));
        assert_eq!(seat, Some(seated()));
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

    fn delivered(home: &Path, hello: &str) -> String {
        let agent = files::read_ports(home).unwrap().agent;
        let mut socket = TcpStream::connect(("127.0.0.1", agent)).unwrap();
        writeln!(socket, "{hello}").unwrap();
        let mut answer = String::new();
        BufReader::new(socket).read_line(&mut answer).unwrap();
        answer.trim().to_string()
    }

    #[test]
    fn a_key_handed_to_a_phone_cannot_stop_the_daemon_run_a_session_or_view_as_the_terminal() {
        let home = scratch("roles");
        let running = start_daemon(&home, Arc::new(Mutex::new(Vec::new())));
        until(|| files::read_ports(&home));
        let phone = files::key(&home).unwrap();
        let viewer = Role::Viewer.held(&home).unwrap();
        let session = Role::Session.held(&home).unwrap();
        let hello = |kind: &str, key: &str| {
            delivered(
                &home,
                &format!(r#"{{"type":"{kind}","key":"{key}","id":"s1","on":true}}"#),
            )
        };
        for kind in ["stop", "phones", "register", "view"] {
            assert!(hello(kind, &phone).contains("wrong remote key"), "{kind}");
        }
        for kind in ["stop", "phones", "register", "phone"] {
            assert!(hello(kind, &viewer).contains("wrong remote key"), "{kind}");
        }
        for kind in ["stop", "phones", "view", "phone"] {
            assert!(hello(kind, &session).contains("wrong remote key"), "{kind}");
        }
        assert!(hello("ping", &phone).contains("pong"));
        assert!(hello("register", &session).contains("registered"));
        assert!(hello("view", &viewer).contains("sessions"));
        assert!(hello("phone", &phone).contains("sessions"));
        assert!(remote::running(&home));
        remote::stop(&home).unwrap();
        running.join().unwrap();
    }

    #[test]
    fn the_daemon_proves_the_secret_first_and_takes_only_a_proof_made_for_its_own_nonce() {
        use remote::roles::{CLIENT_SIDE, DAEMON_SIDE, proving, signed};
        let home = scratch("proof");
        let running = start_daemon(&home, Arc::new(Mutex::new(Vec::new())));
        let agent = until(|| files::read_ports(&home)).agent;
        let secret = files::secret(&home).unwrap();
        let ours = "ab".repeat(32);
        let greet = |role: Role, kind: &str, nonce: Option<&str>| {
            let mut socket = TcpStream::connect(("127.0.0.1", agent)).unwrap();
            writeln!(socket, r#"{{"type":"challenge","nonce":"{ours}"}}"#).unwrap();
            let mut reader = BufReader::new(socket.try_clone().unwrap());
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let answer = json::parse(line.trim()).unwrap();
            let expected = signed(&proving(&secret), DAEMON_SIDE, &[&ours]);
            assert_eq!(
                answer.get("proof").and_then(|v| v.as_str()),
                Some(&*expected)
            );
            let theirs = answer.get("nonce").and_then(|v| v.as_str()).unwrap();
            let theirs = nonce.unwrap_or(theirs).to_string();
            let proof = signed(&role.key(&secret), CLIENT_SIDE, &[&theirs, &ours]);
            writeln!(socket, r#"{{"type":"{kind}","proof":"{proof}"}}"#).unwrap();
            line.clear();
            reader.read_line(&mut line).unwrap();
            line
        };
        assert!(greet(Role::Control, "ping", None).contains("pong"));
        assert!(greet(Role::Viewer, "phones", None).contains("wrong remote key"));
        let replayed = "cd".repeat(32);
        assert!(greet(Role::Control, "ping", Some(&replayed)).contains("wrong remote key"));
        remote::stop(&home).unwrap();
        running.join().unwrap();
    }

    #[test]
    fn an_event_needs_no_key_and_only_the_program_decides_whether_it_is_taken() {
        let home = scratch("events");
        let running = start_daemon(&home, Arc::new(Mutex::new(Vec::new())));
        until(|| files::read_ports(&home));
        let good = r#"{"type":"event","watch":"w","token":"good","headers":[],"body":"{}"}"#;
        assert_eq!(delivered(&home, good), r#"{"type":"accepted"}"#);
        let bad = good.replace("good", "bad");
        assert_eq!(
            delivered(&home, &bad),
            r#"{"type":"error","status":404,"text":"no such webhook"}"#
        );
        let keyless = r#"{"type":"phones","on":true}"#;
        assert!(delivered(&home, keyless).contains("wrong remote key"));
        remote::stop(&home).unwrap();
        running.join().unwrap();
    }

    fn lasting(home: &Path, idle: Duration) -> thread::JoinHandle<()> {
        let home = home.to_path_buf();
        thread::spawn(move || {
            daemon::run(Daemon {
                home: &home,
                agent_address: "127.0.0.1:0",
                computer: "Test Mac",
                identity: Arc::new(remote::people::Keyed { home: home.clone() }),
                team: daemon::Team::default(),
                launch: Arc::new(|_| Ok(None)),
                built: 7,
                gateway: Arc::new(|_| Ok(0)),
                events: Arc::new(|_| Ok(())),
                pages: Arc::new(NoPages),
                web: Arc::new(NoWeb),
                begin: Box::new(|_| {}),
                busy: Arc::new(|| false),
                working: Arc::new(|| 2),
                idle,
            })
            .unwrap();
        })
    }

    fn linked(home: &Path, session: &str, origin: Origin) -> Link {
        let link = Link::default();
        let joining = Joining {
            home,
            session,
            origin,
            ticket: None,
        };
        link.connect(&joining, Status::default()).unwrap();
        link
    }

    #[test]
    fn a_daemon_stays_while_a_session_is_linked_and_leaves_once_nothing_is() {
        let home = scratch("idle");
        let running = lasting(&home, Duration::from_millis(300));
        until(|| files::read_ports(&home));
        let link = linked(&home, "s1", Origin::Phone);
        thread::sleep(Duration::from_millis(900));
        assert!(remote::running(&home));
        link.unlink();
        running.join().unwrap();
        assert_eq!(files::read_ports(&home), None);
        assert!(remote::journal::tail(&home, 1).contains("nothing left to run"));
    }

    #[test]
    fn a_second_daemon_gives_way_to_the_one_that_runs() {
        let home = scratch("single");
        let first = lasting(&home, Duration::from_secs(60));
        let ports = until(|| files::read_ports(&home));
        lasting(&home, Duration::from_secs(60)).join().unwrap();
        assert_eq!(files::read_ports(&home), Some(ports));
        assert!(remote::running(&home));
        remote::stop(&home).unwrap();
        first.join().unwrap();
    }

    #[test]
    fn its_status_counts_the_sessions_and_only_a_stop_of_everything_ends_them() {
        let home = scratch("status");
        let running = lasting(&home, Duration::from_secs(60));
        until(|| files::read_ports(&home));
        let link = linked(&home, "s1", Origin::Phone);
        let overview = until(|| {
            let found = remote::overview(&home).unwrap();
            (found.sessions == 1).then_some(found)
        });
        assert_eq!(overview.pid, u64::from(std::process::id()));
        assert_eq!((overview.phone, overview.working), (0, 2));
        link.busy(true);
        until(|| (remote::overview(&home).unwrap().working == 3).then_some(()));
        let waits = remote::updates(&home, "waiting");
        assert_eq!(waits, Ok("1".to_string()));
        remote::stop(&home).unwrap();
        running.join().unwrap();
        until(|| (!link.linked()).then_some(()));
        assert!(!link.ended());
        let again = lasting(&home, Duration::from_secs(60));
        until(|| files::read_ports(&home));
        let link = linked(&home, "s1", Origin::Phone);
        until(|| (remote::overview(&home).unwrap().sessions == 1).then_some(()));
        remote::stop_all(&home).unwrap();
        again.join().unwrap();
        until(|| link.ended().then_some(()));
    }

    #[test]
    fn a_web_page_is_asked_of_the_daemon_with_the_folder_and_environment() {
        let home = scratch("pages");
        let running = lasting(&home, Duration::from_secs(60));
        until(|| files::read_ports(&home));
        let page = |plugin| remote::Page {
            plugin,
            workspace: "/work",
            environment: vec![("A".into(), "b".into())],
        };
        assert_eq!(
            remote::open_page(&home, &page("flow")),
            Ok("/work 1".into())
        );
        let refused = remote::open_page(&home, &page("other")).unwrap_err();
        assert_eq!(refused, "no other");
        assert_eq!(remote::close_page(&home, "flow"), Ok(true));
        assert_eq!(remote::close_page(&home, "other"), Ok(false));
        let pages = remote::overview(&home).unwrap().pages;
        assert_eq!(pages, ["http://127.0.0.1:1"]);
        assert_eq!(remote::overview(&home).unwrap().web, "http://127.0.0.1:2");
        assert!(remote::web(&home, true).unwrap().ends_with("#code=x"));
        assert_eq!(remote::web(&home, false), Ok(String::new()));
        remote::stop(&home).unwrap();
        running.join().unwrap();
    }

    #[test]
    fn a_session_links_again_by_itself_to_the_daemon_that_takes_over() {
        let home = scratch("relink");
        let first = lasting(&home, Duration::from_secs(60));
        until(|| files::read_ports(&home));
        let link = linked(&home, "s1", Origin::Phone);
        remote::stop(&home).unwrap();
        first.join().unwrap();
        let second = lasting(&home, Duration::from_secs(60));
        let listed = until(|| {
            let viewer = remote::Viewer::connect(&home).ok()?;
            viewer.sessions().ok().filter(|all| !all.is_empty())
        });
        assert_eq!(listed[0].id, "s1");
        remote::stop_all(&home).unwrap();
        second.join().unwrap();
        until(|| link.ended().then_some(()));
    }

    #[test]
    fn a_session_asks_for_a_daemon_when_none_comes_back() {
        let home = scratch("revive");
        let first = lasting(&home, Duration::from_secs(60));
        until(|| files::read_ports(&home));
        let link = Link::default();
        let (kept, started) = (home.clone(), Arc::new(Mutex::new(Vec::new())));
        let revived = Arc::clone(&started);
        link.revived_by(Arc::new(move || {
            let running = lasting(&kept, Duration::from_secs(60));
            revived.lock().unwrap().push(running);
            Ok(())
        }));
        let joining = Joining {
            home: &home,
            session: "s1",
            origin: Origin::Phone,
            ticket: None,
        };
        link.connect(&joining, Status::default()).unwrap();
        remote::stop(&home).unwrap();
        first.join().unwrap();
        let start = Instant::now();
        let back = || !started.lock().unwrap().is_empty() && link.linked();
        while !back() && start.elapsed() < Duration::from_secs(15) {
            thread::sleep(Duration::from_millis(50));
        }
        assert!(back());
        remote::stop_all(&home).unwrap();
        for running in started.lock().unwrap().drain(..) {
            running.join().unwrap();
        }
    }

    #[test]
    fn a_session_sends_its_terminal_to_another_one_and_follows_a_new_id() {
        let home = scratch("visit");
        let running = lasting(&home, Duration::from_secs(60));
        until(|| files::read_ports(&home));
        let link = linked(&home, "s1", Origin::Phone);
        let seen = watched(&link);
        let mut viewer = remote::Viewer::connect(&home).unwrap();
        until(|| viewer.sessions().ok().filter(|all| !all.is_empty()));
        viewer.open("s1", (80, 24), &seated()).unwrap();
        let joined = until(|| seen.lock().unwrap().first().cloned());
        let remote::Phone::Joined { phone, .. } = joined else {
            panic!("expected a join, got {joined:?}");
        };
        let mut next = || {
            until(|| match viewer.next(Duration::from_millis(50)) {
                remote::Seen::Quiet | remote::Seen::Sessions(_) => None,
                other => Some(other),
            })
        };
        assert!(link.rename("s9", Status::default()));
        assert_eq!(next(), remote::Seen::Moved("s9".to_string()));
        link.visit(phone, "/work", "s2");
        let wanted = remote::Seen::Visit {
            workspace: "/work".to_string(),
            session: "s2".to_string(),
        };
        assert_eq!(next(), wanted);
        remote::stop_all(&home).unwrap();
        assert_eq!(next(), remote::Seen::Closed);
        running.join().unwrap();
    }

    #[test]
    fn a_person_enters_with_their_own_key_and_is_cut_off_once_it_is_removed() {
        let home = scratch("people");
        let running = lasting(&home, Duration::from_secs(60));
        until(|| files::read_ports(&home));
        let _link = linked(&home, "s1", Origin::Phone);
        until(|| (remote::overview(&home).unwrap().sessions == 1).then_some(()));
        let key = remote::people::add(&home, "ana", access::Role::Viewer).unwrap();
        let mut ana = Phone::connect(&home, &key).unwrap();
        ana.next("sessions");
        ana.send(r#"{"type":"end","session":"s1"}"#);
        ana.next("error");
        remote::people::remove(&home, "ana").unwrap();
        remote::dismiss(&home, "ana").unwrap();
        until(|| (ana.line() == json::Value::Null).then_some(()));
        assert!(Phone::connect(&home, &key).is_err());
        assert_eq!(remote::overview(&home).unwrap().sessions, 1);
        remote::stop(&home).unwrap();
        running.join().unwrap();
    }
}
