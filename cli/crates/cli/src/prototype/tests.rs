use super::*;
use local::sandbox::network::Network;
use local::sandbox::{Sandbox, Settings};
use local::shell::Shell;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use testkit::{Rig, args};

const APP: &str = r#"<!doctype html><meta charset="utf-8"><title>Pedidos</title><body><script type="module" src="/app.js"></script>"#;
const SCREEN: &str = r#"import { orders } from "/SWITCH/api.js";
const given = new URLSearchParams(location.search).get("SWITCH") || "";
const pick = (name) => Number(given.split(",").find((each) => each.startsWith(`${name}:`))?.split(":")[1] || 0);
const filter = ["<nav><button>Todos</button><button>Abertos</button></nav>", "<input placeholder='Buscar pedido'>"][pick("Filtro da lista")];
const all = await orders();
const list = [`<table border>${all.map((each) => `<tr><td>${each}</td></tr>`).join("")}</table>`, `<ol>${all.map((each) => `<li>${each}</li>`).join("")}</ol>`][pick("Lista")];
setTimeout(() => (document.body.innerHTML = filter + list), 700);
"#;
const MOCK: &str = "export const orders = async () => [\"Ana\", \"Rafael\"];\n";
const SERVE: &str = r#"import { createServer } from "node:http";
import { readFileSync } from "node:fs";
createServer((asked, answer) => {
  const path = new URL(asked.url, "http://a").pathname;
  try {
    const body = readFileSync(`.${path === "/" ? "/index.html" : path}`);
    answer.writeHead(200, { "content-type": path.endsWith(".js") ? "text/javascript" : "text/html" }).end(body);
  } catch {
    answer.writeHead(404).end();
  }
}).listen(5173, "127.0.0.1");
"#;
const SHOW: &str = r#"{"action":"show","install":"mkdir -p node_modules && echo done > node_modules/kept","serve":"node serve.mjs","port":5173,"path":"/","width":800,"height":500,"decisions":[{"name":"Lista","options":["Tabela","Por dia"]},{"name":"Filtro da lista","options":["Abas","Busca"]}]}"#;

fn sandbox(root: &str, image: &str, network: Network) -> Sandbox {
    let settings = Settings {
        runtime: "docker".to_string(),
        image: image.to_string(),
        network,
        memory: "1500m".to_string(),
        cpus: String::new(),
        mounts: Vec::new(),
        variables: Vec::new(),
    };
    Sandbox::new(settings, root)
}

type Told = Arc<Mutex<Vec<(Value, Vec<Vec<u8>>)>>>;

fn kept(board: &Path, event: &Value) -> Vec<Vec<u8>> {
    let mut tasks = fs::read_dir(board.join("prototypes")).unwrap();
    let folder = tasks.next().unwrap().unwrap().path().join("shown");
    let shown = Shown::read(event.get("shown").unwrap()).unwrap();
    let names = shown.shots.iter().chain([&shown.patch]);
    let taken = names.map(|name| fs::read(folder.join(name)).unwrap());
    let taken = taken.collect();
    fs::write(folder.join(toolbox::tasks::ANSWER), "").unwrap();
    taken
}

fn tool(draft: Sandbox, home: &Path, mode: &str) -> (Prototype, Told) {
    let current = Current::default();
    current.set(builtin::modes::named(mode).unwrap());
    let told = Arc::new(Mutex::new(Vec::new()));
    let heard = Arc::clone(&told);
    let board = home.join(BOARD);
    let tool = Prototype {
        draft,
        home: home.to_path_buf(),
        mode: current,
        tries: Mutex::default(),
        tell: Box::new(move |event| {
            let taken = kept(&board, &event);
            heard.lock().unwrap().push((event, taken));
        }),
    };
    (tool, told)
}

#[test]
fn it_runs_only_while_planning_and_with_a_network() {
    let rig = Rig::new();
    let prepare = args(r#"{"action":"prepare"}"#);
    let shared = sandbox("/work", "a", Network::Shared);
    let (built, _) = tool(shared, Path::new("/home"), "accept_edits");
    let why = built.run(&rig.ctx(), &prepare).unwrap_err();
    assert!(why.contains("only while planning"), "{why}");
    let off = sandbox("/work", "a", Network::Off);
    let (offline, _) = tool(off, Path::new("/home"), "plan");
    let why = offline.run(&rig.ctx(), &prepare).unwrap_err();
    assert!(why.contains("no network") && why.contains("DrawScreen"));
    assert!(built.read_only() && built.main_only() && built.one_at_a_time());
}

#[test]
fn a_settled_decision_is_told_by_its_pick_alone() {
    let given = r#"{"decisions":[{"name":"List","options":["Table","By day"],"picked":"By day"},{"name":"Filter","options":["Tabs","Search"]}]}"#;
    let choices = toolbox::prototype::decisions(&args(given)).unwrap();
    let told = decided(&choices);
    assert!(!told[0].open() && told[1].open());
    assert_eq!(told[0].options[0].name, "By day");
}

fn git(at: &Path, words: &[&str]) {
    let who = ["-c", "user.name=a", "-c", "user.email=a@a.invalid"];
    let mut git = testing::apart("git");
    let ran = git.args(who).args(words).current_dir(at).output().unwrap();
    let said = String::from_utf8_lossy(&ran.stderr);
    assert!(ran.status.success(), "{words:?}: {said}");
}

fn project(home: &Path) -> (PathBuf, PathBuf) {
    let files = [
        ("index.html", APP),
        ("app.js", "document.body.textContent = 1;\n"),
        ("serve.mjs", SERVE),
        (".gitignore", "node_modules\n"),
    ];
    projected(home, "t1", &files)
}

fn projected(home: &Path, task: &str, files: &[(&str, &str)]) -> (PathBuf, PathBuf) {
    let (repository, root) = (home.join("shop"), home.join("board/tasks").join(task));
    fs::create_dir_all(&repository).unwrap();
    fs::create_dir_all(&root).unwrap();
    git(&repository, &["init", "-q"]);
    for (name, text) in files {
        fs::create_dir_all(repository.join(name).parent().unwrap()).unwrap();
        fs::write(repository.join(name), text).unwrap();
    }
    git(&repository, &["add", "-A"]);
    git(&repository, &["commit", "-qm", "begin"]);
    let tree = root.join("shop");
    let made = tree.to_string_lossy().into_owned();
    git(&repository, &["worktree", "add", "-qb", "task", &made]);
    (root, tree)
}

fn apart(taken: &[Vec<u8>]) -> usize {
    let mut shots = taken[..taken.len() - 1].to_vec();
    shots.sort();
    shots.dedup();
    shots.len()
}

fn housed(name: &str) -> PathBuf {
    let cache = PathBuf::from(std::env::var("HOME").unwrap()).join(".cache/sandbox-tests");
    let home = cache.join(format!("{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&home);
    fs::create_dir_all(&home).unwrap();
    home
}

#[test]
fn two_decisions_of_two_options_give_four_pictures_and_a_patch_that_applies() {
    let Ok(image) = std::env::var(sys::brand::variable("DOCKER_IMAGE")) else {
        return;
    };
    let home = housed("prototype");
    let (root, tree) = project(&home);
    let place = root.to_string_lossy().into_owned();
    let hidden = home.to_string_lossy().into_owned();
    let sandbox = sandbox(&place, &image, Network::Shared).hiding(&hidden);
    let shell = Shell::new(Vec::new()).confined(sandbox);
    let (tool, told) = tool(shell.draft().unwrap(), &home, "plan");
    let picks = [vec!["Por dia".to_string()], vec!["Abas".to_string()]];
    let rig = Rig::new().person_answers(Some(picks.to_vec()));
    let files = local::files::Files;
    let mut ctx = rig.ctx();
    (ctx.root, ctx.files, ctx.shell) = (&place, &files, &shell);

    let said = tool.run(&ctx, &args(r#"{"action":"prepare"}"#)).unwrap();
    let (copy, switch) = (toolbox::tasks::prototype(&root).join("shop"), switch());
    assert!(said.contains(&switch) && said.contains(&*copy.to_string_lossy()));
    fs::write(tree.join("serve.mjs"), format!("{SERVE}\n")).unwrap();
    let same = tool.run(&ctx, &args(SHOW)).unwrap_err();
    assert!(same.contains("same as the project"), "{same}");
    fs::create_dir(copy.join(&switch)).unwrap();
    fs::write(copy.join(&switch).join("api.js"), MOCK).unwrap();
    fs::write(copy.join("app.js"), "document.body.textContent = 22;\n").unwrap();
    let equal = tool.run(&ctx, &args(SHOW)).unwrap_err();
    assert!(equal.contains("does not read"), "{equal}");
    fs::write(copy.join("app.js"), SCREEN.replace("SWITCH", &switch)).unwrap();
    let answer = tool.run(&ctx, &args(SHOW)).unwrap();
    assert!(answer.contains("Lista: Por dia\nFiltro da lista: Abas"));
    assert_eq!(*rig.front.askers.lock().unwrap(), ["Prototype"]);

    let dead = SHOW.replace("node serve.mjs", "echo broken; exit 1");
    let dead = tool.run(&ctx, &args(&dead)).unwrap_err();
    assert!(
        dead.contains("ended before") && dead.contains("broken"),
        "{dead}"
    );

    let told = told.lock().unwrap();
    assert_eq!((told.len(), apart(&told[0].1)), (1, 4));
    let patch = home.join("p.diff");
    fs::write(&patch, told[0].1.last().unwrap()).unwrap();
    let held = fs::read_to_string(&patch).unwrap();
    assert!(
        !held.contains("api.js b/")
            && !held.contains("serve.mjs")
            && !held.contains("node_modules"),
        "{held}"
    );
    assert_eq!(
        fs::read_to_string(tree.join("app.js")).unwrap(),
        "document.body.textContent = 1;\n"
    );
    git(&tree, &["apply", &patch.to_string_lossy()]);
    drop((tool, shell));
    let _ = fs::remove_dir_all(&home);
}

const PACKAGE: &str = r#"{"name":"shop","private":true,"type":"module","dependencies":{"react":"^19.0.0","react-dom":"^19.0.0"},"devDependencies":{"@vitejs/plugin-react":"^5.0.0","vite":"^7.0.0"}}"#;
const VITE: [(&str, &str); 6] = [
    ("package.json", PACKAGE),
    (".gitignore", "node_modules\n"),
    (
        "vite.config.js",
        "import react from \"@vitejs/plugin-react\";\nexport default { plugins: [react()] };\n",
    ),
    (
        "index.html",
        "<!doctype html><meta charset=\"utf-8\"><div id=\"root\"></div><script type=\"module\" src=\"/src/main.jsx\"></script>\n",
    ),
    (
        "src/main.jsx",
        "import { createRoot } from \"react-dom/client\";\nimport { Orders } from \"./Orders.jsx\";\ncreateRoot(document.getElementById(\"root\")).render(<Orders />);\n",
    ),
    (
        "src/Orders.jsx",
        "export const Orders = () => <h1>Pedidos</h1>;\n",
    ),
];
const ORDERS: &str = r#"import { useEffect, useState } from "react";
import { orders } from "./SWITCH/api.js";

const given = new URLSearchParams(location.search).get("SWITCH") || "";
const pick = (name) => Number(given.split(",").find((each) => each.startsWith(`${name}:`))?.split(":")[1] || 0);

export function Orders() {
  const [all, setAll] = useState([]);
  useEffect(() => void orders().then(setAll), []);
  const filter = pick("Filtro") ? <input placeholder="Buscar pedido" /> : <nav><button>Todos</button><button>Abertos</button></nav>;
  const list = pick("Lista") ? <ol>{all.map((each) => <li key={each}>{each}</li>)}</ol> : <table border="1"><tbody>{all.map((each) => <tr key={each}><td>{each}</td></tr>)}</tbody></table>;
  return <main><h1>Pedidos</h1>{filter}{list}</main>;
}
"#;
const SHOWN: &str = r#"{"action":"show","install":"npm install --no-package-lock --no-audit --no-fund","serve":"echo made > src/made.txt; npx vite --host 127.0.0.1 --port 5173 --strictPort","port":5173,"path":"/","width":800,"height":500,"decisions":[{"name":"Lista","options":["Tabela","Por dia"]},{"name":"Filtro","options":["Abas","Busca"]}]}"#;

fn vite_is_shown((home, sandbox): (&Path, Sandbox), (root, tree): (&Path, &Path)) {
    let place = root.to_string_lossy().into_owned();
    let shell = Shell::new(Vec::new()).confined(sandbox);
    let (tool, told) = tool(shell.draft().unwrap(), home, "plan");
    let picks = [vec!["Por dia".to_string()], vec!["Busca".to_string()]];
    let rig = Rig::new().person_answers(Some(picks.to_vec()));
    let files = local::files::Files;
    let mut ctx = rig.ctx();
    (ctx.root, ctx.files, ctx.shell) = (&place, &files, &shell);
    tool.run(&ctx, &args(r#"{"action":"prepare"}"#)).unwrap();
    let (copy, switch) = (toolbox::tasks::prototype(root).join("shop"), switch());
    fs::create_dir(copy.join("src").join(&switch)).unwrap();
    fs::write(copy.join("src").join(&switch).join("api.js"), MOCK).unwrap();
    fs::write(
        copy.join("src/Orders.jsx"),
        ORDERS.replace("SWITCH", &switch),
    )
    .unwrap();
    let answer = tool.run(&ctx, &args(SHOWN)).unwrap();
    assert!(answer.contains("Lista: Por dia\nFiltro: Busca"), "{answer}");
    let told = told.lock().unwrap();
    let shown = Shown::read(told[0].0.get("shown").unwrap()).unwrap();
    assert_eq!(shown.repository, "shop");
    assert_eq!(apart(&told[0].1), 4);
    let patch = home.join("p.diff");
    fs::write(&patch, told[0].1.last().unwrap()).unwrap();
    let away = tool.draft.elsewhere().is_some();
    assert_eq!(copy.join("node_modules").exists(), !away);
    git(tree, &["apply", &patch.to_string_lossy()]);
    let built = fs::read_to_string(tree.join("src/Orders.jsx")).unwrap();
    assert!(tree.join("src/made.txt").exists());
    assert!(built.contains(&switch) && !tree.join("src").join(&switch).exists());
}

#[test]
fn a_vite_project_is_shown_with_its_own_components() {
    let Ok(image) = std::env::var(sys::brand::variable("DOCKER_IMAGE")) else {
        return;
    };
    let home = housed("vite");
    let (root, tree) = projected(&home, "t2", &VITE);
    let place = root.to_string_lossy().into_owned();
    let sandbox = sandbox(&place, &image, Network::Shared).hiding(&home.to_string_lossy());
    vite_is_shown((&home, sandbox), (&root, &tree));
    let _ = fs::remove_dir_all(&home);
}

struct Open;

impl worker::program::Access for Open {
    fn token(&self) -> Result<String, String> {
        Ok("t".to_string())
    }

    fn renewed(&self, _refused: &str) -> Result<String, String> {
        Ok("t".to_string())
    }
}

fn sending(home: &Path, id: &str) -> local::sandbox::Away {
    let exe = std::env::current_exe().unwrap();
    let built = exe.parent().unwrap().parent().unwrap().join("program");
    assert!(built.is_file(), "build it first with cargo build -p cli");
    let (program, placed) = (home.join("sends"), home.join("board/placed").join(id));
    let named = |suffix: &str| sys::brand::variable(suffix);
    let script = format!(
        "#!/bin/sh\n{}='{}' {}={id} exec '{}' \"$@\"\n",
        named("HOME"),
        home.display(),
        toolbox::tasks::variable(),
        built.display()
    );
    let mut writer = std::process::Command::new("sh")
        .args(["-c", "cat > \"$1\" && chmod 755 \"$1\"", "sh"])
        .arg(&program)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    std::io::Write::write_all(&mut writer.stdin.take().unwrap(), script.as_bytes()).unwrap();
    assert!(writer.wait().unwrap().success());
    fs::create_dir_all(placed.parent().unwrap()).unwrap();
    fs::write(&placed, format!("{id}\nMac\n")).unwrap();
    local::sandbox::Away { program, placed }
}

#[test]
fn a_vite_project_of_a_task_on_a_worker_is_shown_from_there() {
    let Ok(image) = std::env::var(sys::brand::variable("DOCKER_IMAGE")) else {
        return;
    };
    let home = housed("vite-away");
    let id = format!("test-vite-{}", std::process::id());
    let hub = worker::Hub::default();
    worker::relay::listen(&hub, &home).unwrap();
    let working = worker::program::Worker {
        address: worker::bridge::bridged(&hub).unwrap(),
        id: id.clone(),
        name: "Mac".to_string(),
        runtime: "docker".to_string(),
        access: Arc::new(Open),
        noted: |_| {},
    };
    let working = std::thread::spawn(move || working.work());
    let since = Instant::now();
    while hub.online().is_empty() {
        assert!(since.elapsed().as_secs() < 30);
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let (root, tree) = projected(&home, &id, &VITE);
    let place = root.to_string_lossy().into_owned();
    let sandbox = sandbox(&place, &image, Network::Shared)
        .hiding(&home.to_string_lossy())
        .placed(sending(&home, &id));
    vite_is_shown((&home, sandbox), (&root, &tree));
    hub.dismiss(&id);
    assert!(working.join().unwrap().is_err());
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn a_board_that_keeps_no_picture_uses_up_the_tries() {
    let rig = Rig::new();
    let home = std::env::temp_dir().join(format!("unkept-{}", std::process::id()));
    let (mut tool, _) = tool(sandbox("/work", "a", Network::Shared), &home, "plan");
    let shown = home.join("shown");
    let place = Place {
        tree: home.join("shop"),
        own: Kept::at(home.join("copies")),
        shown: shown.clone(),
        copy: home.join("copy"),
        switch: "prototype_1".to_string(),
    };
    tool.tell = Box::new(move |_| {
        fs::write(shown.join(toolbox::tasks::ANSWER), "no room").unwrap();
    });
    let (ctx, asked) = (rig.ctx(), asked(&args(SHOW)).unwrap());
    let taken = Taken {
        shots: vec![b"one".to_vec()],
        patch: b"diff".to_vec(),
    };
    let once = || {
        let handed = tool.handed(&ctx, (&place, &asked), &taken);
        tool.counted(&ctx, handed, Duration::ZERO).unwrap_err()
    };
    assert!(once().contains("no room") && !once().contains(GIVE_UP));
    assert!(once().contains(GIVE_UP) && tool.tries().left().is_none());
    let _ = fs::remove_dir_all(home);
}
