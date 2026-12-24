use super::{client, proved};

fn impostor(
    home: &std::path::Path,
    answer: &'static str,
    connections: usize,
) -> (u16, std::thread::JoinHandle<Vec<String>>) {
    use std::io::{BufRead, BufReader, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let agent = listener.local_addr().unwrap().port();
    crate::files::write_ports(home, crate::files::Ports { agent }).unwrap();
    let heard = std::thread::spawn(move || {
        let mut heard = Vec::new();
        for _ in 0..connections {
            let (mut socket, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(socket.try_clone().unwrap());
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            heard.push(line.clone());
            writeln!(socket, "{answer}").unwrap();
            line.clear();
            socket
                .set_read_timeout(Some(std::time::Duration::from_millis(300)))
                .unwrap();
            if reader.read_line(&mut line).is_ok() && !line.is_empty() {
                heard.push(line);
            }
        }
        heard
    });
    (agent, heard)
}

fn scratch_home(name: &str) -> std::path::PathBuf {
    let home = std::env::temp_dir().join(format!("remote-link-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    home
}

fn keys_of(home: &std::path::Path) -> Vec<String> {
    let secret = crate::files::secret(home).unwrap();
    vec![
        crate::files::key(home).unwrap(),
        crate::roles::control(&secret),
        secret,
    ]
}

#[test]
fn a_daemon_of_an_older_build_gets_no_key_and_is_said_to_need_a_restart() {
    let home = scratch_home("older");
    let (_, heard) = impostor(&home, r#"{"type":"error","text":"wrong remote key"}"#, 2);
    let started = std::time::Instant::now();
    let probed = client::probe(&home);
    assert_eq!(probed, Err(proved::unproven()));
    assert!(probed.unwrap_err().contains("daemon run"));
    assert!(started.elapsed() < std::time::Duration::from_secs(2));
    assert_eq!(crate::process::ensure(&home), Err(proved::unproven()));
    let heard = heard.join().unwrap().join("");
    assert!(heard.contains("challenge"));
    for key in keys_of(&home) {
        assert!(!heard.contains(&key), "a key reached the listener");
    }
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn a_listener_that_cannot_prove_the_secret_gets_no_key_and_nothing_is_asked_of_it() {
    let home = scratch_home("impostor");
    let fake = r#"{"type":"proof","proof":"00","nonce":"0000000000000000000000000000000000000000000000000000000000000000"}"#;
    let (_, heard) = impostor(&home, fake, 1);
    assert_eq!(client::stop(&home), Err(proved::unproven()));
    let heard = heard.join().unwrap().join("");
    for key in keys_of(&home) {
        assert!(!heard.contains(&key), "a key reached the listener");
    }
    assert!(!heard.contains("stop"));
    let _ = std::fs::remove_dir_all(&home);
}
