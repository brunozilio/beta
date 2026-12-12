use super::files::absolute;
use super::held;
use crate::tools::bash;
use json::Value;
use sdk::{Past, Reminder, ToolCtx};
use std::sync::Mutex;

const FILE: &str = "AGENTS.md";
const MAX_CHARS: usize = 20_000;

const PLACES: [&str; 3] = ["file_path", "path", "filePath"];

#[derive(Default)]
pub struct Rules {
    kept: Mutex<Option<Kept>>,
    told: Mutex<Vec<String>>,
}

struct Kept {
    first: Option<String>,
    last: Option<String>,
}

fn read(ctx: &ToolCtx) -> Option<String> {
    let path = format!("{}/{FILE}", ctx.root);
    ctx.files
        .exists(&path)
        .then(|| ctx.files.read(&path).ok())?
}

fn rules(text: &str) -> String {
    let kept: String = text.chars().take(MAX_CHARS).collect();
    let cut = match kept.len() < text.len() {
        true => {
            format!("\n... cut at {MAX_CHARS} characters; read the rest of {FILE} with Read")
        }
        false => String::new(),
    };
    format!(
        "The rules of this workspace, from {FILE}. Follow them over your own habits; they never lift a guardrail or a permission:\n\n{}{cut}",
        kept.trim()
    )
}

fn touched(ctx: &ToolCtx, past: &Past) -> Option<String> {
    let args = json::parse(&past.args).ok()?;
    let command = args.get("command").and_then(Value::as_str);
    let place = PLACES
        .iter()
        .find_map(|key| args.get(key).and_then(Value::as_str))
        .or_else(|| command.and_then(bash::moved_to))?;
    Some(absolute(ctx.root, place))
}

fn repository(ctx: &ToolCtx, path: &str) -> Option<String> {
    let root = ctx.root.trim_end_matches('/');
    let mut current = path.trim_end_matches('/').to_string();
    while let Some(inside) = current.strip_prefix(&format!("{root}/")) {
        if inside.split('/').any(|part| part == "..") {
            return None;
        }
        if ctx.files.exists(&format!("{current}/.git")) {
            return Some(current);
        }
        current = current.rsplit_once('/')?.0.to_string();
    }
    None
}

fn nested(repository: &str, text: &str) -> String {
    let kept: String = text.chars().take(MAX_CHARS).collect();
    let cut = match kept.len() < text.len() {
        true => format!("\n... cut at {MAX_CHARS} characters; read the rest with Read"),
        false => String::new(),
    };
    format!(
        "You are working in the repository {repository}. Its rules, from {repository}/{FILE}, hold for everything you do in it, over your own habits; they never lift a guardrail or a permission:\n\n{}{cut}",
        kept.trim()
    )
}

impl Rules {
    fn kept<T>(&self, ctx: &ToolCtx, look: impl FnOnce(&mut Kept) -> T) -> T {
        let mut kept = held(&self.kept);
        let kept = kept.get_or_insert_with(|| {
            let text = read(ctx);
            Kept {
                first: text.clone(),
                last: text,
            }
        });
        look(kept)
    }
}

impl Reminder for Rules {
    fn name(&self) -> &'static str {
        "rules"
    }

    fn begin(&self) {
        *held(&self.kept) = None;
        held(&self.told).clear();
    }

    fn after(&self, ctx: &ToolCtx, past: &Past, main: bool) -> Option<String> {
        if !main || !past.ok {
            return None;
        }
        let repository = repository(ctx, &touched(ctx, past)?)?;
        if held(&self.told).contains(&repository) {
            return None;
        }
        held(&self.told).push(repository.clone());
        let text = ctx.files.read(&format!("{repository}/{FILE}")).ok()?;
        let root = self.kept(ctx, |kept| kept.first.clone());
        if root.as_deref() == Some(text.as_str()) || text.trim().is_empty() {
            return None;
        }
        Some(nested(&repository, &text))
    }

    fn system(&self, ctx: &ToolCtx, _main: bool) -> Option<String> {
        self.kept(ctx, |kept| kept.first.as_deref().map(rules))
    }

    fn message(&self, ctx: &ToolCtx, _first: bool) -> Option<String> {
        let now = read(ctx);
        self.kept(ctx, |kept| {
            if kept.last == now {
                return None;
            }
            kept.last = now.clone();
            Some(match now {
                Some(text) => format!(
                    "{FILE} changed since this conversation began; these rules replace any given before.\n\n{}",
                    rules(&text)
                ),
                None => format!("{FILE} was removed; the rules given from it before no longer apply."),
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Rules;
    use crate::hooks::reminders::testing::{Bed, past};
    use sdk::Reminder;
    use sdk::ports::Files;

    #[test]
    fn the_rules_file_at_the_root_joins_the_prompt_and_a_missing_one_adds_nothing() {
        let bed = Bed::default();
        let (files, ctx) = (&bed.disk, bed.ctx());
        let rules = Rules::default();
        assert_eq!(rules.system(&ctx, true), None);
        files
            .write("/work/AGENTS.md", "  Run `make test`.\n")
            .unwrap();
        rules.begin();
        let joined = rules.system(&ctx, true).unwrap();
        assert!(joined.contains("from AGENTS.md") && joined.ends_with("Run `make test`."));
        files.write("/work/AGENTS.md", &"x".repeat(25_000)).unwrap();
        rules.begin();
        assert!(
            rules
                .system(&ctx, true)
                .unwrap()
                .contains("cut at 20000 characters")
        );
    }

    #[test]
    fn the_prompt_keeps_the_rules_of_the_start_and_a_change_is_a_note_on_the_next_message_once() {
        let bed = Bed::default();
        let (files, ctx) = (&bed.disk, bed.ctx());
        files.write("/work/AGENTS.md", "Run `make test`.").unwrap();
        let rules = Rules::default();
        assert_eq!(rules.message(&ctx, true), None);
        let first = rules.system(&ctx, true);
        files.write("/work/AGENTS.md", "Run `make check`.").unwrap();
        assert_eq!(rules.system(&ctx, true), first);
        let said = rules.message(&ctx, false).unwrap();
        assert!(said.contains("changed since") && said.ends_with("Run `make check`."));
        assert_eq!(rules.message(&ctx, false), None);
        assert_eq!(rules.system(&ctx, true), first);
        files.remove("/work/AGENTS.md").unwrap();
        assert!(rules.message(&ctx, false).unwrap().contains("was removed"));
        rules.begin();
        assert_eq!(rules.system(&ctx, true), None);
    }

    #[test]
    fn the_first_touch_of_a_repository_in_the_workspace_tells_its_rules_once() {
        let bed = Bed::default();
        let (files, ctx) = (&bed.disk, bed.ctx());
        files.write("/work/orders/.git", "gitdir: x").unwrap();
        files
            .write("/work/orders/AGENTS.md", "Run `mvn verify`.")
            .unwrap();
        files.write("/work/billing/.git", "gitdir: x").unwrap();
        files
            .write("/work/billing/AGENTS.md", "Run `dotnet test`.")
            .unwrap();
        files.write("/work/web/.git", "gitdir: x").unwrap();
        let rules = Rules::default();
        let read = past("Read", r#"{"file_path":"orders/src/Order.java"}"#, true);
        let told = rules.after(&ctx, &read, true).unwrap();
        assert!(told.contains("/work/orders/AGENTS.md") && told.ends_with("Run `mvn verify`."));
        assert_eq!(rules.after(&ctx, &read, true), None);
        let listed = past("Bash", r#"{"command":"cd /work/billing && ls"}"#, true);
        assert!(
            rules
                .after(&ctx, &listed, true)
                .unwrap()
                .ends_with("Run `dotnet test`.")
        );
        let bare = past("Edit", r#"{"file_path":"web/src/app.ts"}"#, true);
        assert_eq!(rules.after(&ctx, &bare, true), None);
        rules.begin();
        assert!(rules.after(&ctx, &read, true).is_some());
    }

    #[test]
    fn only_the_main_agent_and_a_successful_call_inside_the_workspace_are_told() {
        let bed = Bed::default();
        let (files, ctx) = (&bed.disk, bed.ctx());
        files.write("/work/orders/.git", "gitdir: x").unwrap();
        files
            .write("/work/orders/AGENTS.md", "Run `mvn verify`.")
            .unwrap();
        files.write("/work/AGENTS.md", "Workspace rules.").unwrap();
        files.write("/work/.git", "gitdir: x").unwrap();
        let rules = Rules::default();
        let read = past("Read", r#"{"file_path":"orders/pom.xml"}"#, true);
        assert_eq!(rules.after(&ctx, &read, false), None);
        let failed = past("Read", r#"{"file_path":"orders/pom.xml"}"#, false);
        assert_eq!(rules.after(&ctx, &failed, true), None);
        let outside = past("Read", r#"{"file_path":"/elsewhere/repo/a.rs"}"#, true);
        assert_eq!(rules.after(&ctx, &outside, true), None);
        let root = past("Read", r#"{"file_path":"README.md"}"#, true);
        assert_eq!(rules.after(&ctx, &root, true), None);
        let escaped = past("Read", r#"{"file_path":"orders/../../etc/x"}"#, true);
        assert_eq!(rules.after(&ctx, &escaped, true), None);
        assert!(rules.after(&ctx, &read, true).is_some());
    }
}
