use json::Value;
use sdk::ports::{Process, Shell};

const PRELUDE: &str = include_str!("prelude.js");
const HELPERS: &str = include_str!("helpers.js");
const SHAPE: &str = include_str!("shape.js");
pub(super) const SLICE_MS: u64 = 100;
const READY_MS: u64 = 10_000;
const ABSENT: &str = "scripts need node 22 or later on the PATH commands get; install it, or turn code mode off in /config";

pub(super) struct Node {
    process: Box<dyn Process>,
    pending: Vec<u8>,
}

pub(super) fn program() -> String {
    let helpers = Value::String(HELPERS.to_string()).to_json();
    format!("const HELPERS = {helpers};\n{SHAPE}\n{PRELUDE}")
}

pub(super) fn command() -> String {
    let packed = encoding::base64::encode(program().as_bytes());
    format!(
        "exec node --permission --disallow-code-generation-from-strings -e 'globalThis.require = require; require(\"node:vm\").runInThisContext(Buffer.from(\"{packed}\", \"base64\").toString(), {{filename: \"prelude.js\"}})'"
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
mod tests {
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
        assert!(line.contains("--permission --disallow-code-generation-from-strings"));
        let program = program();
        assert!(program.contains("vm.createContext"));
        assert!(program.contains("const HELPERS = ") && program.contains("const SHAPE = "));
        let packed = encoding::base64::encode(program.as_bytes());
        assert!(line.contains(&packed));
    }
}
