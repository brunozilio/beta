mod data;
mod scripting;
mod systems;

use data::{CONFIG, CSS, JSON, MARKUP, SQL};
use scripting::{LUA, PYTHON, RUBY, SCRIPT, SHELL};
use systems::{C_FAMILY, GO, RUST};

use super::Lang;

pub fn language(path: &str) -> Option<&'static Lang> {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let extension = name.rsplit_once('.').map_or(name, |(_, ext)| ext);
    Some(match extension.to_ascii_lowercase().as_str() {
        "rs" => &RUST,
        "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" | "mts" | "cts" => &SCRIPT,
        "py" | "pyi" => &PYTHON,
        "go" => &GO,
        "c" | "h" | "cc" | "cpp" | "cxx" | "hpp" | "hh" | "java" | "kt" | "kts" | "cs"
        | "swift" | "scala" | "dart" | "m" | "mm" | "php" | "zig" => &C_FAMILY,
        "rb" | "rake" | "gemspec" => &RUBY,
        "sh" | "bash" | "zsh" | "fish" | "makefile" | "mk" | "dockerfile" => &SHELL,
        "toml" | "yaml" | "yml" | "ini" | "cfg" | "conf" | "env" | "properties" => &CONFIG,
        "json" | "jsonc" | "jsonl" => &JSON,
        "css" | "scss" | "less" => &CSS,
        "html" | "htm" | "xml" | "svg" | "vue" | "svelte" => &MARKUP,
        "sql" => &SQL,
        "lua" => &LUA,
        _ => return None,
    })
}
