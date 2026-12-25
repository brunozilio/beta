use super::*;
use crate::host::serve::tests::extension::node;

#[test]
fn a_rule_acts_from_the_first_page_a_new_tab_opens() {
    if !node() {
        return;
    }
    let bundle = std::env::temp_dir().join(format!("browser-logic-{}.mjs", std::process::id()));
    std::fs::write(&bundle, code()).unwrap();
    let ran = std::process::Command::new("node")
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/src/logic/tests/intercept.mjs"
        ))
        .arg(&bundle)
        .output()
        .unwrap();
    let _ = std::fs::remove_file(&bundle);
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
}

#[test]
fn imports_and_exports_become_the_module_table() {
    let mut exported = Vec::new();
    assert_eq!(
        converted(r#"import { a, b as c } from "./x.js";"#, &mut exported),
        r#"const { a, b: c } = __m["x"];"#
    );
    assert_eq!(
        converted(r#"import * as s from "./shortcuts.js";"#, &mut exported),
        r#"const s = __m["shortcuts"];"#
    );
    assert_eq!(
        converted(r#"import { NAME } from "../config.js";"#, &mut exported),
        r#"const { NAME } = __m["config"];"#
    );
    assert_eq!(
        converted("export async function go(x) {", &mut exported),
        "async function go(x) {"
    );
    assert_eq!(
        converted("export class ToolError extends Error {", &mut exported),
        "class ToolError extends Error {"
    );
    assert_eq!(exported, ["go", "ToolError"]);
}

#[test]
fn every_module_imports_only_what_comes_before_it() {
    let mut known = vec!["config".to_string(), "agent".to_string()];
    for (name, source) in MODULES {
        for line in source.lines().filter(|line| line.starts_with("import ")) {
            let made = imported(line).unwrap_or_default();
            let key = made
                .rsplit("__m[\"")
                .next()
                .unwrap_or_default()
                .trim_end_matches("\"];");
            assert!(known.iter().any(|known| known == key), "{name}: {line}");
        }
        known.push(name.to_string());
    }
    let code = code();
    assert!(
        !code
            .lines()
            .any(|line| line.starts_with("import ") || line.starts_with("export "))
    );
    assert!(!code.contains("{{"));
    assert!(code.contains("globalThis.__logic = __m[\"main\"].handlers;"));
}

#[test]
fn every_file_of_the_logic_folder_is_bundled() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("logic");
    for entry in std::fs::read_dir(&root).unwrap().flatten() {
        let file = entry.file_name().to_string_lossy().into_owned();
        let stem = file.trim_end_matches(".js");
        let bundled = stem == "agent" || MODULES.iter().any(|(name, _)| *name == stem);
        assert!(bundled, "not bundled: {file}");
    }
}
