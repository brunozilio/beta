use json::Value;
use sdk::{Attempt, Past};
use testkit::Memory;

pub struct Held {
    tool: String,
    args: Value,
    paths: Vec<String>,
    granted: Vec<String>,
    edits: bool,
    read_only: bool,
    files: Memory,
}

impl Held {
    pub fn with_file(self, path: &str, text: &str) -> Held {
        let _ = sdk::ports::Files::write(&self.files, path, text);
        self
    }

    pub fn granting(self, paths: &[&str]) -> Held {
        Held {
            granted: paths.iter().map(|path| (*path).to_string()).collect(),
            ..self
        }
    }

    pub fn get(&self) -> Attempt<'_> {
        Attempt {
            tool: &self.tool,
            args: &self.args,
            read_only: self.read_only,
            edits: self.edits,
            paths: &self.paths,
            granted: &self.granted,
            root: "/work/app",
            files: &self.files,
        }
    }
}

pub fn attempt(tool: &str, args: &str, paths: &[&str]) -> Held {
    Held {
        tool: tool.to_string(),
        args: json::parse(args).unwrap(),
        paths: paths.iter().map(|path| (*path).to_string()).collect(),
        granted: Vec::new(),
        edits: false,
        read_only: false,
        files: Memory::default(),
    }
}

pub fn read(paths: &[&str]) -> Held {
    Held {
        read_only: true,
        ..attempt("read_file", "{}", paths)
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
