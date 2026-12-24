#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpStream;
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;
    use std::time::{Duration, Instant};

    use remote::daemon::{self, Daemon};
    use remote::files;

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

    fn start_daemon(home: &Path) -> thread::JoinHandle<()> {
        lasting(home, Duration::from_secs(60), Arc::default())
    }

    fn lasting(home: &Path, idle: Duration, runs: Arc<AtomicUsize>) -> thread::JoinHandle<()> {
        let home = home.to_path_buf();
        thread::spawn(move || {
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
                address: "127.0.0.1:0",
                built: 7,
                events,
                pages: Arc::new(NoPages),
                web: Arc::new(NoWeb),
                begin: Box::new(|_| {}),
                busy: Arc::new(|| false),
                working: Arc::new(|| 2),
                runs: Arc::new(move || runs.load(Ordering::SeqCst)),
                idle,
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

    fn delivered(home: &Path, hello: &str) -> String {
        let agent = files::read_ports(home).unwrap().agent;
        let mut socket = TcpStream::connect(("127.0.0.1", agent)).unwrap();
        writeln!(socket, "{hello}").unwrap();
        let mut answer = String::new();
        BufReader::new(socket).read_line(&mut answer).unwrap();
        answer.trim().to_string()
    }

    #[test]
    fn no_key_sent_as_it_is_opens_the_daemon_not_even_the_right_one() {
        let home = scratch("roles");
        let running = start_daemon(&home);
        until(|| files::read_ports(&home));
        let owner = files::key(&home).unwrap();
        let control = remote::roles::control(&files::secret(&home).unwrap());
        for key in [owner, control] {
            for kind in ["ping", "stop", "web", "register", "view", "phone"] {
                let hello = format!(r#"{{"type":"{kind}","key":"{key}","on":true}}"#);
                assert!(
                    delivered(&home, &hello).contains("wrong remote key"),
                    "{kind}"
                );
            }
        }
        assert_eq!(remote::built(&home), Some(7));
        remote::stop(&home).unwrap();
        running.join().unwrap();
    }

    #[test]
    fn the_daemon_proves_the_secret_first_and_takes_only_a_proof_made_for_its_own_nonce() {
        use remote::roles::{CLIENT_SIDE, DAEMON_SIDE, control, proving, signed};
        let home = scratch("proof");
        let running = start_daemon(&home);
        let agent = until(|| files::read_ports(&home)).agent;
        let secret = files::secret(&home).unwrap();
        let ours = "ab".repeat(32);
        let greet = |key: &str, kind: &str, nonce: Option<&str>| {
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
            let proof = signed(key, CLIENT_SIDE, &[&theirs, &ours]);
            writeln!(socket, r#"{{"type":"{kind}","proof":"{proof}"}}"#).unwrap();
            line.clear();
            reader.read_line(&mut line).unwrap();
            line
        };
        let control = control(&secret);
        assert!(greet(&control, "ping", None).contains("pong"));
        assert!(greet(&secret, "web", None).contains("wrong remote key"));
        let replayed = "cd".repeat(32);
        assert!(greet(&control, "ping", Some(&replayed)).contains("wrong remote key"));
        remote::stop(&home).unwrap();
        running.join().unwrap();
    }

    #[test]
    fn an_event_needs_no_key_and_only_the_program_decides_whether_it_is_taken() {
        let home = scratch("events");
        let running = start_daemon(&home);
        until(|| files::read_ports(&home));
        let good = r#"{"type":"event","watch":"w","token":"good","headers":[],"body":"{}"}"#;
        assert_eq!(delivered(&home, good), r#"{"type":"accepted"}"#);
        let bad = good.replace("good", "bad");
        assert_eq!(
            delivered(&home, &bad),
            r#"{"type":"error","status":404,"text":"no such webhook"}"#
        );
        let keyless = r#"{"type":"web","on":true}"#;
        assert!(delivered(&home, keyless).contains("wrong remote key"));
        remote::stop(&home).unwrap();
        running.join().unwrap();
    }

    #[test]
    fn a_daemon_stays_while_a_watch_runs_and_leaves_once_nothing_does() {
        let home = scratch("idle");
        let runs = Arc::new(AtomicUsize::new(1));
        let running = lasting(&home, Duration::from_millis(300), Arc::clone(&runs));
        until(|| files::read_ports(&home));
        thread::sleep(Duration::from_millis(900));
        assert!(remote::running(&home));
        runs.store(0, Ordering::SeqCst);
        running.join().unwrap();
        assert_eq!(files::read_ports(&home), None);
        assert!(remote::journal::tail(&home, 1).contains("nothing left to run"));
    }

    #[test]
    fn a_second_daemon_gives_way_to_the_one_that_runs() {
        let home = scratch("single");
        let first = start_daemon(&home);
        let ports = until(|| files::read_ports(&home));
        start_daemon(&home).join().unwrap();
        assert_eq!(files::read_ports(&home), Some(ports));
        assert!(remote::running(&home));
        remote::stop(&home).unwrap();
        first.join().unwrap();
    }

    #[test]
    fn its_status_counts_the_runs_of_the_watches_beside_the_work_of_the_board() {
        let home = scratch("status");
        let runs = Arc::new(AtomicUsize::new(0));
        let running = lasting(&home, Duration::from_secs(60), Arc::clone(&runs));
        until(|| files::read_ports(&home));
        let overview = remote::overview(&home).unwrap();
        assert_eq!(overview.pid, u64::from(std::process::id()));
        assert_eq!(overview.working, 2);
        runs.store(1, Ordering::SeqCst);
        assert_eq!(remote::working(&home), Ok(3));
        assert_eq!(remote::updates(&home, "waiting"), Ok("1".to_string()));
        remote::stop_all(&home).unwrap();
        running.join().unwrap();
        assert_eq!(remote::working(&home), Ok(0));
    }

    #[test]
    fn a_web_page_is_asked_of_the_daemon_with_the_folder_and_environment() {
        let home = scratch("pages");
        let running = start_daemon(&home);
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
}
