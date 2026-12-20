use super::*;
use crate::tools::code::testing::Talk;

#[test]
fn a_line_split_across_reads_is_heard_once_it_ends() {
    let (talk, _) = Talk::saying(&["{\"done\":", "{}}\n{\"ready\":true}\n"]);
    let mut node = Node::talking(Box::new(talk));
    assert_eq!(node.heard().unwrap(), None);
    let first = node.heard().unwrap().unwrap();
    assert!(first.get("done").is_some());
    assert!(node.heard().unwrap().unwrap().get("ready").is_some());
    assert_eq!(node.heard().unwrap(), None);
}

#[test]
fn the_runner_starts_hardened_with_the_prelude_in_its_command() {
    let line = command();
    assert!(
        line.contains("exec env -i \"$node\" --permission --disallow-code-generation-from-strings")
    );
    assert!(!line.contains("globalThis.require"));
    let program = program();
    assert!(
        program.contains("vm.createContext({}")
            && program.starts_with("(function (require) {\n\"use strict\";")
    );
    assert!(program.contains("const HELPERS = ") && program.contains("const SHAPE = "));
    let packed = encoding::base64::encode(program.as_bytes());
    assert!(line.contains(&packed));
}

const PROBE: &str = r#"(function (require) {
  "use strict";
  const out = { env: ["RUNNER_SECRET", "PATH", "HOME"].filter((name) => name in process.env) };
  const tried = (name, act) => {
    try {
      act();
      out[name] = "reached";
    } catch (error) {
      out[name] = error.code ?? String(error);
    }
  };
  tried("read", () => require("node:fs").readFileSync(process.execPath));
  tried("write", () => require("node:fs").writeFileSync("probe-written", "x"));
  tried("child", () => require("node:child_process").execFileSync(process.execPath, ["--version"]));
  tried("worker", () => new (require("node:worker_threads").Worker)("1", { eval: true }));
  tried("inspector", () => require("node:inspector").open(0));
  const said = () => process.stdout.write(JSON.stringify(out) + "\n");
  try {
    const socket = require("node:net").createConnection(9, "127.0.0.1");
    socket.on("error", (error) => { out.net = error.code; said(); });
    socket.on("connect", () => { out.net = "reached"; socket.destroy(); said(); });
  } catch (error) {
    out.net = error.code;
    said();
  }
})"#;

fn node_major() -> Option<u32> {
    let ran = std::process::Command::new("node")
        .args(["-p", "process.versions.node.split('.')[0]"])
        .output()
        .ok()?;
    String::from_utf8_lossy(&ran.stdout).trim().parse().ok()
}

#[test]
fn the_runner_process_itself_reaches_no_file_command_worker_inspector_or_environment() {
    let Some(major) = node_major() else {
        return;
    };
    let folder = std::env::temp_dir().join(format!("demo-runner-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let ran = std::process::Command::new("sh")
        .args(["-c", &launch(PROBE)])
        .current_dir(&folder)
        .env("RUNNER_SECRET", "kept out")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&ran.stdout).into_owned();
    let out = json::parse(said.trim()).unwrap_or_else(|_| panic!("{said}"));
    assert_eq!(out.get("env"), Some(&Value::Array(Vec::new())), "{said}");
    for scope in ["read", "write", "child", "worker", "inspector"] {
        let code = out.get(scope).and_then(Value::as_str);
        assert_eq!(code, Some("ERR_ACCESS_DENIED"), "{scope}: {said}");
    }
    if major >= 25 {
        let code = out.get("net").and_then(Value::as_str);
        assert_eq!(code, Some("ERR_ACCESS_DENIED"), "{said}");
    }
    assert!(!folder.join("probe-written").exists());
    let _ = std::fs::remove_dir_all(&folder);
}
