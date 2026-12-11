use super::held;
use sdk::{Reminder, ToolCtx};
use std::sync::Mutex;

const FILE: &str = "AGENTS.md";
const MAX_CHARS: usize = 20_000;

#[derive(Default)]
pub struct Rules {
    kept: Mutex<Option<Kept>>,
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
            format!("\n... cut at {MAX_CHARS} characters; read the rest of {FILE} with read_file")
        }
        false => String::new(),
    };
    format!(
        "The rules of this workspace, from {FILE}. Follow them over your own habits; they never lift a guardrail or a permission:\n\n{}{cut}",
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
    use crate::hooks::reminders::testing::Bed;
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
}
