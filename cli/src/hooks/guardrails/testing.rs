use json::Value;
use sdk::{Attempt, Past};
use testkit::Memory;

pub struct Held {
    tool: String,
    args: Value,
    paths: Vec<String>,
    edits: bool,
    read_only: bool,
    files: Memory,
}

impl Held {
    pub fn with_args(self, args: &str) -> Held {
        Held {
            args: json::parse(args).unwrap(),
            ..self
        }
    }

    pub fn named(self, tool: &str) -> Held {
        Held {
            tool: tool.to_string(),
            ..self
        }
    }

    pub fn files(&self) -> &Memory {
        &self.files
    }

    pub fn get(&self) -> Attempt<'_> {
        Attempt {
            tool: &self.tool,
            args: &self.args,
            read_only: self.read_only,
            edits: self.edits,
            paths: &self.paths,
            root: "/work/app",
            files: &self.files,
            skill: None,
        }
    }
}

pub fn attempt(tool: &str, args: &str, paths: &[&str]) -> Held {
    Held {
        tool: tool.to_string(),
        args: json::parse(args).unwrap(),
        paths: paths.iter().map(|path| (*path).to_string()).collect(),
        edits: false,
        read_only: false,
        files: Memory::default(),
    }
}

pub fn read(paths: &[&str]) -> Held {
    Held {
        read_only: true,
        ..attempt("Read", "{}", paths)
    }
}

pub fn edit(paths: &[&str]) -> Held {
    Held {
        edits: true,
        ..attempt("Edit", "{}", paths)
    }
}

pub fn past(tool: &str, args: &str, ok: bool) -> Past {
    Past {
        tool: tool.to_string(),
        args: json::parse(args).unwrap().to_json(),
        ok,
    }
}
