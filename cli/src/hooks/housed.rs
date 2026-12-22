use json::Value;
use sdk::hook::{Event, Hook, HookCtx, HookResult, Update};
use sdk::ports::Files;
use std::sync::{Mutex, PoisonError};

const KEYS: [(&str, &str); 7] = [
    ("Read", "file_path"),
    ("Write", "file_path"),
    ("Edit", "file_path"),
    ("NotebookEdit", "notebook_path"),
    ("Grep", "path"),
    ("Glob", "path"),
    ("RepoMap", "folder"),
];
const MOST: usize = 64;
const GLOB: &str = "Glob";
const PATTERN: &str = "pattern";
const WILD: [char; 5] = ['*', '?', '[', '{', '\\'];

struct Housed {
    root: String,
    trees: Vec<String>,
    notes: Mutex<Vec<(String, String)>>,
}

pub fn hook(root: &str, trees: &[String]) -> Option<Box<dyn Hook>> {
    let root = root.trim_end_matches('/').to_string();
    let named = |tree: &String| Some(tree.strip_prefix(&root)?.strip_prefix('/')?.to_string());
    let trees: Vec<String> = trees.iter().filter_map(named).collect();
    let found = !trees.is_empty();
    found.then(|| {
        let notes = Mutex::default();
        Box::new(Housed { root, trees, notes }) as Box<dyn Hook>
    })
}

fn first(path: &str) -> &str {
    path.split('/').next().unwrap_or_default()
}

impl Housed {
    fn below<'a>(&self, path: &'a str) -> Option<&'a str> {
        let path = match path.strip_prefix(&self.root) {
            Some(rest) => rest.strip_prefix('/')?,
            None => path.trim_start_matches("./"),
        };
        let own = matches!(first(path), "" | "." | ".." | "~" | toolbox::brand::FOLDER);
        (!own).then_some(path)
    }

    fn one(&self, holds: impl Fn(&&String) -> bool) -> Option<&String> {
        let mut found = self.trees.iter().filter(holds);
        found.next().filter(|_| found.next().is_none())
    }

    fn house(&self, files: &dyn Files, path: &str) -> Option<&String> {
        let at = |place: &str| files.exists(&format!("{}/{place}", self.root));
        if at(path) {
            return None;
        }
        if self.trees.iter().any(|tree| at(&format!("{tree}/{path}"))) {
            return self.one(|tree| at(&format!("{tree}/{path}")));
        }
        if at(first(path)) {
            return None;
        }
        match self.trees.as_slice() {
            [only] => Some(only),
            _ if path.contains('/') => self.one(|tree| at(&format!("{tree}/{}", first(path)))),
            _ => None,
        }
    }

    fn whole(&self, files: &dyn Files, path: &str) -> Option<(String, &String)> {
        let below = self.below(path)?;
        let tree = self.house(files, below)?;
        Some((format!("{tree}/{below}"), tree))
    }

    fn globbed(&self, files: &dyn Files, args: &Value) -> Option<(String, &String)> {
        let pattern = args.get(PATTERN).and_then(Value::as_str)?;
        let below = self.below(pattern).filter(|_| args.get("path").is_none())?;
        let fixed = below.split('/').take_while(|part| !part.contains(WILD));
        let lead = fixed.collect::<Vec<_>>().join("/");
        if lead.is_empty() || !below.contains('/') {
            return None;
        }
        let tree = self.house(files, &lead)?;
        Some((format!("{tree}/{below}"), tree))
    }
}

fn changed(args: &Value, key: &str, value: &str) -> Value {
    let Value::Object(fields) = args else {
        return args.clone();
    };
    let each = fields.iter().map(|(name, given)| match name == key {
        true => (name.clone(), Value::String(value.to_string())),
        false => (name.clone(), given.clone()),
    });
    Value::Object(each.collect())
}

impl Hook for Housed {
    fn name(&self) -> &str {
        "housed"
    }

    fn event(&self) -> &str {
        super::guardrails::BEFORE
    }

    fn run(&self, ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        let Event::PreToolUse { attempt, .. } = event else {
            return Ok(HookResult::default());
        };
        let Some((_, key)) = KEYS.iter().find(|(tool, _)| *tool == attempt.tool) else {
            return Ok(HookResult::default());
        };
        if ctx.root.trim_end_matches('/') != self.root {
            return Ok(HookResult::default());
        }
        let given = attempt.args.get(key).and_then(Value::as_str);
        let (key, found) = match given {
            Some(path) => (*key, self.whole(attempt.files, path)),
            None if attempt.tool == GLOB => (PATTERN, self.globbed(attempt.files, attempt.args)),
            None => return Ok(HookResult::default()),
        };
        let mut notes = self.notes.lock().unwrap_or_else(PoisonError::into_inner);
        let Some((path, tree)) = found else {
            let call = attempt.args.to_json();
            let at = notes.iter().position(|(args, _)| *args == call);
            let note = at.map(|at| notes.remove(at).1);
            return Ok(note.map_or_else(HookResult::default, HookResult::context));
        };
        let args = changed(attempt.args, key, &path);
        if notes.len() >= MOST {
            notes.remove(0);
        }
        let note = format!("This was taken from the repository in {tree}: {path}");
        notes.push((args.to_json(), note));
        Ok(HookResult::update(Update::Args(args)))
    }
}

#[cfg(test)]
mod tests;
