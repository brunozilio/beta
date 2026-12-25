use super::*;
use local::sandbox::network::Network;
use local::sandbox::{Sandbox, Settings};
use local::shell::Shell;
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
        memory: "512m".to_string(),
        cpus: String::new(),
        mounts: Vec::new(),
        variables: Vec::new(),
    };
    Sandbox::new(settings, root)
}

fn tool(draft: Sandbox, home: &Path, mode: &str) -> (Prototype, Arc<Mutex<Vec<Value>>>) {
    let current = Current::default();
    current.set(builtin::modes::named(mode).unwrap());
    let told = Arc::new(Mutex::new(Vec::new()));
    let heard = Arc::clone(&told);
    let tool = Prototype {
        draft,
        home: home.to_path_buf(),
        mode: current,
        tries: Mutex::default(),
        tell: Box::new(move |event| heard.lock().unwrap().push(event)),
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
    let (repository, root) = (home.join("shop"), home.join("board/tasks/t1"));
    fs::create_dir_all(&repository).unwrap();
    fs::create_dir_all(&root).unwrap();
    git(&repository, &["init", "-q"]);
    fs::write(repository.join("index.html"), APP).unwrap();
    fs::write(
        repository.join("app.js"),
        "document.body.textContent = 1;\n",
    )
    .unwrap();
    fs::write(repository.join("serve.mjs"), SERVE).unwrap();
    fs::write(repository.join(".gitignore"), "node_modules\n").unwrap();
    git(&repository, &["add", "-A"]);
    git(&repository, &["commit", "-qm", "begin"]);
    let tree = root.join("shop");
    let made = tree.to_string_lossy().into_owned();
    git(&repository, &["worktree", "add", "-qb", "task", &made]);
    (root, tree)
}

fn apart(folder: &Path, shown: &Shown) -> usize {
    let read = |name: &String| fs::read(folder.join(name)).unwrap();
    let mut shots: Vec<Vec<u8>> = shown.shots.iter().map(read).collect();
    shots.sort();
    shots.dedup();
    shots.len()
}

#[test]
fn two_decisions_of_two_options_give_four_pictures_and_a_patch_that_applies() {
    let Ok(image) = std::env::var(sys::brand::variable("DOCKER_IMAGE")) else {
        return;
    };
    let cache = PathBuf::from(std::env::var("HOME").unwrap()).join(".cache/sandbox-tests");
    let home = cache.join(format!("prototype-{}", std::process::id()));
    let _ = fs::remove_dir_all(&home);
    fs::create_dir_all(&home).unwrap();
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
    let shown = Shown::read(told[0].get("shown").unwrap()).unwrap();
    let folder = toolbox::tasks::shown(&root);
    assert_eq!((told.len(), apart(&folder, &shown)), (1, 4));
    let patch = folder.join(CHANGES);
    let held = fs::read_to_string(&patch).unwrap();
    assert!(
        !held.contains("api.js b/") && !held.contains("node_modules"),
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
