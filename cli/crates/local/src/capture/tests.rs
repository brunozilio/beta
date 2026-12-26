use super::{
    BLANK, NEEDED, SIGNATURE, SILENT, Shot, TAKES, blank, command, image, picture, roomy,
    unanswered,
};
use crate::sandbox::network::Network;
use crate::sandbox::{Sandbox, Settings};
use crate::shell::Shell;
use sdk::ports::Shell as _;
use std::fs;
use std::time::{Duration, Instant};

fn shot(path: &str) -> Shot {
    Shot {
        port: 5173,
        path: path.to_string(),
        width: 800,
        height: 300,
    }
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = [SIGNATURE, b"\0\0\0\rIHDR"].concat();
    bytes.extend(width.to_be_bytes());
    bytes.extend(height.to_be_bytes());
    bytes
}

#[test]
fn a_shot_names_only_a_page_of_the_container() {
    assert!(shot("/a?p=List:0,Filter:1").checked().is_ok());
    for path in ["", "@evil.example/", "http://x", "/a b", "/\n", "/é"] {
        assert!(shot(path).checked().is_err(), "{path:?}");
    }
    let odd: [fn(&mut Shot); 3] = [
        |shot| shot.port = 0,
        |shot| shot.width = 9_000,
        |shot| shot.height = 1,
    ];
    for change in odd {
        let mut asked = shot("/");
        change(&mut asked);
        assert!(command(("docker", "box"), ("1:1", &[]), &asked).is_err());
    }
}

#[test]
fn the_browser_joins_the_draft_and_holds_nothing() {
    let marks = ["x.task=t1".to_string()];
    let (line, _) = command(("docker", "box"), ("7:8", &marks), &shot("/a")).unwrap();
    let words: Vec<String> = line
        .get_args()
        .map(|word| word.to_string_lossy().into_owned())
        .collect();
    let has = |wanted: &str| words.iter().any(|word| word == wanted);
    for wanted in ["container:box", "7:8", "--rm", "ALL", "no-new-privileges"] {
        assert!(has(wanted), "{wanted}: {words:?}");
    }
    assert!(has("x.task=t1") && has(&image()) && !has("--mount") && !has("-v"));
    assert_eq!(words[words.len() - 3..], ["5173", "/a", "800,300"]);
}

#[test]
fn an_answer_is_a_picture_of_the_size_asked_or_the_reason() {
    let asked = shot("/");
    assert_eq!(picture((true, png(800, 300)), &asked), Ok(png(800, 300)));
    assert!(picture((true, png(801, 300)), &asked).is_err());
    assert!(picture((true, b"<html>".to_vec()), &asked).is_err());
    let told = picture((false, b"the page is blank\n".to_vec()), &asked);
    assert_eq!(told, Err("the page is blank".to_string()));
    assert!(picture((false, Vec::new()), &asked).is_err());
}

#[test]
fn a_server_short_of_memory_takes_no_picture() {
    assert!(roomy(Some(NEEDED - 1)).unwrap_err().contains("memory"));
    assert!(roomy(Some(NEEDED)).is_ok() && roomy(None).is_ok());
}

#[test]
fn a_page_not_served_yet_is_told_from_a_blank_one() {
    assert!(TAKES.contains(&format!("f\"{SILENT}")));
    let says = |start: &str| TAKES.contains(&format!("\"{start}"));
    assert!(says(BLANK));
    assert!(unanswered("nothing answers on port 5173 of the prototype"));
    assert!(blank("the page is blank: it drew one flat color"));
    assert!(!blank("cancelled") && !unanswered("cancelled"));
}

const LATE: &str = "<body><script>setTimeout(()=>fetch('/d.json').then(r=>r.json()).then(d=>document.body.textContent=location.search+d.n),1500)</script>";
const LIVE: &str = "<style>@keyframes in{from{opacity:0}}h1{animation:in 1.2s 1.2s both}</style><body><script>new EventSource('/events');setTimeout(()=>fetch('/slow').then(()=>document.body.innerHTML='<h1>Ana</h1>'),300)</script>";
const STILL: &str = "<body><h1>Ana</h1>";
const TIMER: &str = "<body><h1>Loading</h1><script>setTimeout(()=>document.querySelector('h1').textContent='Ana',3500)</script>";
const FETCH: &str = "<body><h1>Loading</h1><script>fetch('/late').then(()=>document.querySelector('h1').textContent='Ana')</script>";
const FRAME: &str = "<body><iframe src=inner.html></iframe>";
const INNER: &str =
    "<style>@keyframes in{from{opacity:0}}h1{animation:in 1s 4s both}</style><h1>Ana</h1>";
const AROUND: &str = "<body><iframe src=still.html></iframe>";
const SERVE: &str = r#"import http.server, time

class Page(http.server.SimpleHTTPRequestHandler):
    def do_GET(self):
        if self.path not in ("/events", "/slow", "/late"):
            return super().do_GET()
        self.send_response(200)
        self.send_header("content-type", "text/event-stream")
        self.end_headers()
        self.wfile.write(b": hi\n\n")
        self.wfile.flush()
        time.sleep({"/events": 60, "/slow": 2, "/late": 7}[self.path])

http.server.ThreadingHTTPServer(("127.0.0.1", 5173), Page).serve_forever()
"#;

fn pages(prototype: &str) {
    for (name, text) in [
        ("index.html", LATE),
        ("flat.html", "<body bgcolor=navy>"),
        ("live.html", LIVE),
        ("still.html", STILL),
        ("timer.html", TIMER),
        ("fetch.html", FETCH),
        ("frame.html", FRAME),
        ("inner.html", INNER),
        ("around.html", AROUND),
        ("serve.py", SERVE),
    ] {
        fs::write(format!("{prototype}/{name}"), text).unwrap();
    }
}

fn settles(draft: &Sandbox) {
    let taken = |path: &str| draft.captured(&shot(path), &|| false).unwrap();
    std::thread::scope(|scope| {
        for (moves, settled) in [
            ("/live.html", "/still.html"),
            ("/timer.html", "/still.html"),
            ("/fetch.html", "/still.html"),
            ("/frame.html", "/around.html"),
        ] {
            scope.spawn(move || assert!(taken(moves) == taken(settled), "{moves}"));
        }
    });
}

#[test]
fn a_page_served_in_the_draft_is_captured() {
    let Ok(named) = std::env::var(sys::brand::variable("DOCKER_IMAGE")) else {
        return;
    };
    let home = std::env::var("HOME").unwrap();
    let root = format!("{home}/.cache/sandbox-tests/capture-{}", std::process::id());
    let prototype = format!("{root}/.agents/prototype");
    fs::create_dir_all(&prototype).unwrap();
    fs::write(format!("{root}/kept"), "task").unwrap();
    let settings = Settings {
        runtime: "docker".to_string(),
        image: named,
        network: Network::Shared,
        memory: "512m".to_string(),
        cpus: String::new(),
        mounts: Vec::new(),
        variables: vec![("TOKEN".to_string(), "secret".to_string())],
    };
    let shell = Shell::new(Vec::new()).confined(Sandbox::new(settings, &root));
    let mark = toolbox::tasks::draft();
    let ran = |line: &str| {
        let ran = shell.run_with(line, &root, 60_000, &[(&mark, "1")]);
        ran.unwrap()
    };
    assert_ne!(ran("echo no > kept").status, 0);
    assert_eq!(ran("echo \"[$TOKEN]\"").text, "[]\n");
    pages(&prototype);
    assert_eq!(
        ran("echo '{\"n\":\"Ana\"}' > .agents/prototype/d.json").status,
        0
    );
    let draft = shell.draft().unwrap();
    let nobody = draft.captured(&shot("/"), &|| false).unwrap_err();
    assert!(nobody.contains("port 5173"), "{nobody}");
    let serve = "cd .agents/prototype && exec python3 serve.py";
    let job = shell.start_with(serve, &root, &[(&mark, "1")]).unwrap();
    let since = Instant::now();
    let first = loop {
        match draft.captured(&shot("/?o=A"), &|| false) {
            Ok(first) => break first,
            Err(why) => assert!(since.elapsed() < Duration::from_secs(30), "{why}"),
        }
    };
    let second = draft.captured(&shot("/?o=B"), &|| false).unwrap();
    assert_ne!(first, second);
    let flat = draft.captured(&shot("/flat.html"), &|| false).unwrap_err();
    assert!(flat.contains("blank"), "{flat}");
    settles(&draft);
    shell.stop(&job).unwrap();
    assert_eq!(fs::read_to_string(format!("{root}/kept")).unwrap(), "task");
    drop((shell, draft));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_picture_the_board_would_not_keep_is_refused_with_the_reason() {
    let mut said = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    said.extend(800u32.to_be_bytes());
    said.extend(300u32.to_be_bytes());
    assert!(picture((true, said.clone()), &shot("/")).is_ok());
    said.resize(5 * 1024 * 1024 + 1, 0);
    let why = picture((true, said), &shot("/")).unwrap_err();
    assert!(why.contains("5 MB"), "{why}");
}

#[test]
fn no_open_container_runs_while_the_draft_is_mounted() {
    let Ok(named) = std::env::var(sys::brand::variable("DOCKER_IMAGE")) else {
        return;
    };
    let home = std::env::var("HOME").unwrap();
    let root = format!("{home}/.cache/sandbox-tests/opened-{}", std::process::id());
    fs::create_dir_all(&root).unwrap();
    let settings = Settings {
        runtime: "docker".to_string(),
        image: named,
        network: Network::Shared,
        memory: "512m".to_string(),
        cpus: String::new(),
        mounts: Vec::new(),
        variables: Vec::new(),
    };
    let shell = Shell::new(Vec::new()).confined(Sandbox::new(settings, &root));
    let mark = toolbox::tasks::draft();
    let swaps = "touch /tmp/here; (while :; do date > beat; sleep 0.1; done) >/dev/null 2>&1 &";
    assert_eq!(shell.run(swaps, &root, 60_000).unwrap().status, 0);
    let draft = shell.run_with("echo 1", &root, 60_000, &[(&mark, "1")]);
    assert_eq!(draft.unwrap().status, 0);
    let beat = fs::read(format!("{root}/beat")).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(1500));
    assert_eq!(fs::read(format!("{root}/beat")).unwrap(), beat);
    let gone = shell.run("test -e /tmp/here", &root, 60_000).unwrap();
    assert_ne!(gone.status, 0);
    drop(shell);
    let _ = fs::remove_dir_all(&root);
}
