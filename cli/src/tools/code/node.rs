use json::Value;
use sdk::ports::{Process, Shell};

const PRELUDE: &str = include_str!("prelude.js");
const HELPERS: &str = include_str!("helpers.js");
const SHAPE: &str = include_str!("shape.js");
const CONTEXT: &str = include_str!("context.js");
pub(super) const SLICE_MS: u64 = 100;
const READY_MS: u64 = 10_000;
const ABSENT: &str = "scripts need node 22.13 or later on the PATH commands get; install it, or turn code mode off in /config";

pub(super) struct Node {
    process: Box<dyn Process>,
    pending: Vec<u8>,
}

pub(super) fn program() -> String {
    let helpers = Value::String(HELPERS.to_string()).to_json();
    let context = Value::String(CONTEXT.to_string()).to_json();
    format!(
        "(function (require) {{\n\"use strict\";\nconst HELPERS = {helpers};\nconst CONTEXT = {context};\n{SHAPE}\n{PRELUDE}\n}})"
    )
}

pub(super) fn command() -> String {
    launch(&program())
}

pub(super) fn launch(program: &str) -> String {
    let packed = encoding::base64::encode(program.as_bytes());
    format!(
        "node=$(command -v node) && exec env -i \"$node\" --permission --disallow-code-generation-from-strings -e 'require(\"node:vm\").runInThisContext(Buffer.from(\"{packed}\", \"base64\").toString(), {{filename: \"prelude.js\"}})(require)'"
    )
}

impl Node {
    pub(super) fn start(shell: &dyn Shell, folder: &str) -> Result<Node, String> {
        let absent = |error: String| format!("{ABSENT} ({error})");
        let process = shell.open(&command(), folder).map_err(absent)?;
        let mut node = Node {
            process,
            pending: Vec::new(),
        };
        let mut waited = 0;
        while waited < READY_MS {
            match node.heard().map_err(absent)? {
                Some(line) if line.get("ready").is_some() => return Ok(node),
                _ => waited += SLICE_MS,
            }
        }
        Err(ABSENT.to_string())
    }

    #[cfg(test)]
    pub(super) fn talking(process: Box<dyn Process>) -> Node {
        Node {
            process,
            pending: Vec::new(),
        }
    }

    pub(super) fn send(&self, message: &Value) -> Result<(), String> {
        let line = format!("{}\n", message.to_json());
        self.process.write(line.as_bytes())
    }

    pub(super) fn heard(&mut self) -> Result<Option<Value>, String> {
        if let Some(line) = self.line() {
            return line.map(Some);
        }
        let bytes = self.process.read(SLICE_MS)?;
        self.pending.extend(bytes);
        self.line().transpose()
    }

    fn line(&mut self) -> Option<Result<Value, String>> {
        let end = self.pending.iter().position(|byte| *byte == b'\n')?;
        let line: Vec<u8> = self.pending.drain(..=end).collect();
        let text = String::from_utf8_lossy(&line);
        Some(json::parse(text.trim()).map_err(|error| {
            format!(
                "the script runner sent a line that is not JSON ({error}); run the script again"
            )
        }))
    }
}

#[cfg(test)]
mod tests;
