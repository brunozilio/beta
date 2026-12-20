#[cfg(test)]
#[path = "doubles/gateway.rs"]
mod gateway;

#[cfg(test)]
mod tests {
    use ::commands::Host;
    use harness::{Parts, Session};
    use sdk::front::Request;
    use sdk::{Answer, Front, Platform, Question, Show};
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::path::PathBuf;
    use std::sync::Mutex;
    use std::thread;

    const ANSWER: &str = concat!(
        "data: {\"id\":\"c1\",\"model\":\"gpt-test\",\"choices\":[{\"index\":0,\"delta\":{\"role\":\"assistant\",\"content\":\"Hello from \"}}]}\n\n",
        "data: {\"id\":\"c1\",\"choices\":[{\"index\":0,\"delta\":{\"content\":\"the wire\"}}]}\n\n",
        "data: {\"id\":\"c1\",\"choices\":[{\"index\":0,\"delta\":{},\"finish_reason\":\"stop\"}]}\n\n",
        "data: {\"id\":\"c1\",\"choices\":[],\"usage\":{\"prompt_tokens\":12,\"completion_tokens\":4}}\n\n",
        "data: [DONE]\n\n",
    );

    #[derive(Default)]
    struct Heard(Mutex<String>);

    impl Front for Heard {
        fn show(&self, event: &Show) {
            if let Show::Text(piece) = event {
                self.0.lock().unwrap().push_str(piece);
            }
        }

        fn approve(&self, _request: &Request) -> Answer {
            Answer::No
        }

        fn ask(&self, _questions: &[Question]) -> Option<Vec<Vec<String>>> {
            None
        }

        fn cancelled(&self) -> bool {
            false
        }
    }

    fn request(stream: &mut impl Read) -> String {
        let mut seen = Vec::new();
        let mut buffer = [0; 4096];
        loop {
            let count = stream.read(&mut buffer).unwrap();
            seen.extend_from_slice(&buffer[..count]);
            let text = String::from_utf8_lossy(&seen).to_lowercase();
            let Some(head) = text.find("\r\n\r\n") else {
                continue;
            };
            let length = text
                .lines()
                .find_map(|line| line.strip_prefix("content-length:"))
                .map_or(0, |value| value.trim().parse::<usize>().unwrap());
            if count == 0 || seen.len() >= head + 4 + length {
                return String::from_utf8_lossy(&seen).into_owned();
            }
        }
    }

    fn served(listener: TcpListener) -> thread::JoinHandle<String> {
        thread::spawn(move || {
            let (mut stream, asked) = loop {
                let (mut stream, _) = listener.accept().unwrap();
                let asked = request(&mut stream);
                if asked.starts_with("POST") {
                    break (stream, asked);
                }
                let missing =
                    "HTTP/1.1 404 Not Found\r\ncontent-length: 2\r\nconnection: close\r\n\r\n{}";
                stream.write_all(missing.as_bytes()).unwrap();
            };
            let head =
                "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n";
            stream.write_all(head.as_bytes()).unwrap();
            for piece in ANSWER.as_bytes().chunks(37) {
                stream.write_all(piece).unwrap();
                stream.flush().unwrap();
            }
            asked
        })
    }

    fn folder() -> PathBuf {
        let name = format!("demo-end-to-end-{}", std::process::id());
        let path = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(path.join("work")).unwrap();
        path
    }

    fn parts<'a>(host: &'a Host<'a>) -> Parts<'a> {
        let reminded = builtin::hooks::reminders::all(&host.platform, Vec::new());
        let heard = builtin::hooks::reminders::split(reminded);
        let guards =
            builtin::hooks::guardrails::all(Vec::new(), &json::Value::Null, &host.home, "");
        let mut hooks = guards.hooks;
        hooks.push(builtin::modes::judge(&builtin::modes::Current::default()));
        hooks.extend(heard);
        hooks.extend(builtin::hooks::prompted());
        hooks.extend(builtin::store::saving(&host.home));
        Parts {
            providers: {
                let signins =
                    builtin::signin::Signins::load(host.config.as_ref(), host.lent.vault, host.env)
                        .unwrap();
                signins
                    .instances(vec![std::sync::Arc::new(super::gateway::Gateway)])
                    .unwrap()
            },
            tools: builtin::tools::all(),
            agents: builtin::agents::all(),
            skills: builtin::skills::all(),
            hooks,
            models: Some(Box::new(builtin::agents::choices::Choices::default())),
            agent_options: Vec::new(),
            agent_about: None,
        }
    }

    #[test]
    fn a_real_provider_answers_through_curl_the_framer_and_the_loop() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = served(listener);
        let folder = folder();
        let home = folder.join("home");
        local::private_folder(&home).unwrap();
        let config = format!(
            "{{\"model\":\"gateway:gpt-test\",\"providers\":{{\"gateway\":{{\"api_key\":\"sk-test-key\",\"base_url\":\"http://127.0.0.1:{port}\"}}}}}}"
        );
        std::fs::write(home.join("config.json"), config).unwrap();
        let machine = local::Machine::new(Vec::new());
        let heard = Heard::default();
        let store = builtin::store::JsonFiles {
            files: &machine.files,
            home: home.to_string_lossy().into_owned(),
        };
        let vault = testkit::Shelf::default();
        let host = Host {
            core: harness::Host {
                config: builtin::store::Store::config(&store).unwrap(),
                front: &heard,
                http: &machine.http,
                clock: &machine.clock,
                random: &machine.random,
                tracer: None,
                platform: Platform {
                    os: std::env::consts::OS.to_string(),
                    arch: std::env::consts::ARCH.to_string(),
                },
                root: folder.join("work").to_string_lossy().into_owned(),
                lent: harness::Lent {
                    files: &machine.files,
                    shell: &machine.shell,
                    vault: &vault,
                    browser: &machine.browser,
                    callback: &machine.callback,
                },
            },
            env: &machine.env,
            home: home.to_string_lossy().into_owned(),
        };
        let parts = parts(&host);
        let mut session = Session::open(parts, &host.core).unwrap();
        let outcome = session.send("hello", None).unwrap();
        let asked = server.join().unwrap();

        assert_eq!(outcome.text, "Hello from the wire");
        assert_eq!(*heard.0.lock().unwrap(), "Hello from the wire");
        assert_eq!((outcome.input, outcome.output), (12, 4));
        assert!(asked.starts_with("POST /chat/completions"), "{asked}");
        assert!(asked.contains("authorization: Bearer sk-test-key"));
        assert!(asked.contains("\"Read\"") && asked.contains("\"Agent\""));
        assert_eq!(store.load(session.id()).unwrap().len(), 2);
        let _ = std::fs::remove_dir_all(&folder);
    }
}
