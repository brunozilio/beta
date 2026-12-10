#[cfg(test)]
mod tests {
    use harness::{Host, Parts, Session};
    use sdk::front::Request;
    use sdk::{Answer, Front, Platform, Question, Show};
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::path::PathBuf;
    use std::sync::Mutex;
    use std::thread;

    const ANSWER: &str = concat!(
        "event: message_start\n",
        "data: {\"type\":\"message_start\",\"message\":{\"id\":\"m1\",\"model\":\"claude-test\",\"usage\":{\"input_tokens\":12,\"output_tokens\":1}}}\n\n",
        "event: content_block_start\n",
        "data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}\n\n",
        "event: content_block_delta\n",
        "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"Hello from \"}}\n\n",
        "event: content_block_delta\n",
        "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"the wire\"}}\n\n",
        "event: content_block_stop\n",
        "data: {\"type\":\"content_block_stop\",\"index\":0}\n\n",
        "event: message_delta\n",
        "data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\"},\"usage\":{\"output_tokens\":4}}\n\n",
        "event: message_stop\n",
        "data: {\"type\":\"message_stop\"}\n\n",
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
        let name = format!("beta-end-to-end-{}", std::process::id());
        let path = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(path.join("work")).unwrap();
        path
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
            "{{\"model\":\"claude:claude-test\",\"providers\":{{\"claude\":{{\"api_key\":\"sk-test-key\",\"base_url\":\"http://127.0.0.1:{port}\"}}}}}}"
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
            files: &machine.files,
            store: &store,
            vault: &vault,
            shell: &machine.shell,
            front: &heard,
            http: &machine.http,
            clock: &machine.clock,
            random: &machine.random,
            browser: &machine.browser,
            callback: &machine.callback,
            tracer: None,
            launcher: None,
            env: &machine.env,
            platform: Platform {
                os: std::env::consts::OS.to_string(),
                arch: std::env::consts::ARCH.to_string(),
            },
            root: folder.join("work").to_string_lossy().into_owned(),
            home: home.to_string_lossy().into_owned(),
        };
        let parts = Parts {
            providers: builtin::ai_providers::registry::registry(),
            tools: builtin::tools::all(),
            agents: builtin::agents::all(),
            skills: builtin::skills::all(),
            modes: builtin::modes::all(),
            guardrails: builtin::hooks::guardrails::all(Vec::new(), &host.home),
            reminders: builtin::hooks::reminders::all(&host.platform),
            styles: builtin::styles::all(),
            prompts: builtin::prompts::standard(),
        };
        let mut session = Session::open(parts, &host).unwrap();
        let outcome = session.send("hello", None).unwrap();
        let asked = server.join().unwrap();

        assert_eq!(outcome.text, "Hello from the wire");
        assert_eq!(*heard.0.lock().unwrap(), "Hello from the wire");
        assert_eq!((outcome.input, outcome.output), (12, 4));
        assert!(asked.starts_with("POST /messages"), "{asked}");
        assert!(asked.contains("authorization: Bearer sk-test-key"));
        assert!(asked.contains("\"read_file\"") && asked.contains("\"agent\""));
        assert_eq!(session.sessions().len(), 1);
        let _ = std::fs::remove_dir_all(&folder);
    }
}
