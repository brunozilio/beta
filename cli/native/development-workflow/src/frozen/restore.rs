use builtin::hooks::guardrails::worktrees;
use json::Value;
use sdk::hook::Work;

const LONGEST: usize = 16_000;
const UNFOLLOWED: [char; 10] = ['\'', '"', '$', '`', '(', '&', ';', '|', '\n', '\\'];
const ABOUT: &str = "Restore frozen acceptance tests from git";

#[derive(Debug, PartialEq, Eq)]
pub struct Restore {
    pub command: String,
    pub paths: Vec<String>,
}

fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

fn placed(path: &str) -> Option<(&str, &str)> {
    let marker = format!("/{}/", worktrees());
    let start = path.find(&marker)? + marker.len();
    let cut = start + path[start..].find('/')?;
    let (tree, file) = (&path[..cut], &path[cut + 1..]);
    (cut > start && !file.is_empty()).then_some((tree, file))
}

fn entering(tree: &str, main: bool) -> String {
    match main || tree.contains(UNFOLLOWED) {
        true => String::new(),
        false => format!("cd {} && ", quoted(tree)),
    }
}

pub fn of(fresh: &[String], main: bool) -> Option<Restore> {
    let mut placed = fresh
        .iter()
        .filter_map(|path| Some((path, placed(path)?)))
        .peekable();
    let (_, (first, _)) = placed.peek()?;
    let mut command = entering(first, main);
    let mut paths = Vec::new();
    for (path, (tree, file)) in placed {
        let one = format!(
            "git -C {} --literal-pathspecs checkout -- {}",
            quoted(tree),
            quoted(file)
        );
        if command.len() + one.len() > LONGEST {
            break;
        }
        if !paths.is_empty() {
            command.push_str("; ");
        }
        command.push_str(&one);
        paths.push(path.clone());
    }
    (!paths.is_empty()).then_some(Restore { command, paths })
}

impl Restore {
    pub fn work(&self) -> Work {
        let text = |text: &str| Value::String(text.to_string());
        Work::Tool {
            tool: "Bash".to_string(),
            args: Value::Object(vec![
                ("command".to_string(), text(&self.command)),
                ("description".to_string(), text(ABOUT)),
            ]),
        }
    }
}

#[cfg(test)]
mod tests;
