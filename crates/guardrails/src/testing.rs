use json::Value;
use sdk::{Attempt, Past};

pub struct Held {
    tool: String,
    args: Value,
    paths: Vec<String>,
}

impl Held {
    pub fn get(&self) -> Attempt<'_> {
        Attempt {
            tool: &self.tool,
            args: &self.args,
            read_only: false,
            edits: false,
            paths: &self.paths,
            root: "/work/app",
        }
    }
}

pub fn attempt(tool: &str, args: &str, paths: &[&str]) -> Held {
    Held {
        tool: tool.to_string(),
        args: json::parse(args).unwrap(),
        paths: paths.iter().map(|path| (*path).to_string()).collect(),
    }
}

pub fn past(tool: &str, args: &str, ok: bool) -> Past {
    Past {
        tool: tool.to_string(),
        args: json::parse(args).unwrap().to_json(),
        ok,
    }
}
