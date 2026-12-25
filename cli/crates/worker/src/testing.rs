use crate::hub::Hub;
use json::Value;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new(name: &str) -> Folder {
        let at = std::env::temp_dir().join(format!("worker-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&at);
        fs::create_dir_all(&at).unwrap();
        Folder(at.canonicalize().unwrap())
    }

    pub fn write(&self, name: &str, text: &str) -> PathBuf {
        let file = self.0.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, text).unwrap();
        file
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn git(folder: &Path, words: &[&str]) {
    let who = ["-c", "user.name=t", "-c", "user.email=t@t"];
    let mut command = Command::new("git");
    let kept = std::env::vars().filter(|(name, _)| name.starts_with("GIT_"));
    for (name, _) in kept {
        command.env_remove(name);
    }
    let ran = command
        .args(who)
        .args(words)
        .current_dir(folder)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .output()
        .unwrap();
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
}

pub fn task(folder: &Folder) -> PathBuf {
    let repo = folder.0.join("repo");
    fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    folder.write("repo/.gitignore", "target/\n");
    folder.write("repo/a.txt", "one\n");
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-qm", "start"]);
    let root = folder.0.join("task");
    fs::create_dir_all(&root).unwrap();
    let tree = root.join("repo");
    git(
        &repo,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "task",
            &tree.to_string_lossy(),
        ],
    );
    root
}

pub fn program(path: impl AsRef<std::ffi::OsStr>, script: &str) {
    let mut writer = std::process::Command::new("sh")
        .args(["-c", "cat > \"$1\" && chmod 755 \"$1\"", "sh"])
        .arg(path)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    std::io::Write::write_all(&mut writer.stdin.take().unwrap(), script.as_bytes()).unwrap();
    assert!(writer.wait().unwrap().success());
}

fn answered(hub: &Hub, socket: TcpStream) -> std::io::Result<()> {
    let mut reader = BufReader::new(socket.try_clone()?);
    let mut writer = socket;
    let mut first = String::new();
    reader.read_line(&mut first)?;
    let target = first.split(' ').nth(1).unwrap_or_default().to_string();
    let mut length = 0;
    loop {
        let mut line = String::new();
        reader.read_line(&mut line)?;
        let line = line.trim().to_ascii_lowercase();
        if line.is_empty() {
            break;
        }
        if let Some(size) = line.strip_prefix("content-length:") {
            length = size.trim().parse().unwrap_or(0);
        }
        if line.starts_with("expect:") {
            writer.write_all(b"HTTP/1.1 100 Continue\r\n\r\n")?;
        }
    }
    let mut bytes = vec![0; length];
    reader.read_exact(&mut bytes)?;
    let (path, query) = target.split_once('?').unwrap_or((&target, ""));
    let what = path.rsplit('/').next().unwrap_or_default();
    let asked = match query.is_empty() {
        true => json::parse(&String::from_utf8_lossy(&bytes)).unwrap_or(Value::Null),
        false => {
            let pairs = query.split('&').filter_map(|pair| pair.split_once('='));
            let each = pairs.map(|(name, value)| match value.parse::<f64>() {
                Ok(number) if name == "from" => (name.to_string(), Value::Number(number)),
                _ => (name.to_string(), Value::String(value.to_string())),
            });
            Value::Object(each.collect())
        }
    };
    let (status, told) = hub.answer(what, ("l", &asked), &bytes);
    let told = told.to_json();
    write!(
        writer,
        "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{told}",
        told.len()
    )
}

pub fn bridged(hub: &Hub) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let hub = hub.clone();
    std::thread::spawn(move || {
        for socket in listener.incoming().flatten() {
            let hub = hub.clone();
            std::thread::spawn(move || answered(&hub, socket));
        }
    });
    address
}
