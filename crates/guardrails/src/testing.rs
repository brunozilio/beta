use json::Value;
use sdk::{Attempt, Past};

pub struct Held {
    tool: String,
    args: Value,
    paths: Vec<String>,
    edits: bool,
}

impl Held {
    pub fn get(&self) -> Attempt<'_> {
        Attempt {
            tool: &self.tool,
            args: &self.args,
            read_only: false,
            edits: self.edits,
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
        edits: false,
    }
}

pub fn edit(paths: &[&str]) -> Held {
    Held {
        edits: true,
        ..attempt("edit_file", "{}", paths)
    }
}

pub fn past(tool: &str, args: &str, ok: bool) -> Past {
    Past {
        tool: tool.to_string(),
        args: json::parse(args).unwrap().to_json(),
        ok,
    }
}
