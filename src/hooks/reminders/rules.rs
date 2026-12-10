use sdk::{Reminder, ToolCtx};

const FILE: &str = "AGENTS.md";
const MAX_CHARS: usize = 20_000;

pub struct Rules;

impl Reminder for Rules {
    fn system(&self, ctx: &ToolCtx) -> Option<String> {
        let path = format!("{}/{FILE}", ctx.root);
        let text = ctx
            .files
            .exists(&path)
            .then(|| ctx.files.read(&path).ok())??;
        let kept: String = text.chars().take(MAX_CHARS).collect();
        let cut = match kept.len() < text.len() {
            true => format!(
                "\n... cut at {MAX_CHARS} characters; read the rest of {FILE} with read_file"
            ),
            false => String::new(),
        };
        Some(format!(
            "The rules of this workspace, from {FILE}. Follow them over your own habits; they never lift a guardrail or a permission:\n\n{}{cut}",
            kept.trim()
        ))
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
        assert_eq!(Rules.system(&ctx), None);
        files
            .write("/work/AGENTS.md", "  Run `make test`.\n")
            .unwrap();
        let joined = Rules.system(&ctx).unwrap();
        assert!(joined.contains("from AGENTS.md") && joined.ends_with("Run `make test`."));
        files.write("/work/AGENTS.md", &"x".repeat(25_000)).unwrap();
        assert!(
            Rules
                .system(&ctx)
                .unwrap()
                .contains("cut at 20000 characters")
        );
    }
}
