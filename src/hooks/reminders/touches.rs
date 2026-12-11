use super::files::absolute;
use crate::tools::lsp::bundle::{Bundle, Touched};
use json::Value;
use sdk::{Past, Reminder, ToolCtx};

const FILE_TOOLS: [&str; 3] = ["read_file", "edit_file", "write_file"];

pub struct Touches {
    pub touched: Touched,
    pub bundles: Vec<Bundle>,
}

impl Reminder for Touches {
    fn name(&self) -> &'static str {
        "touches"
    }

    fn after(&self, ctx: &ToolCtx, past: &Past, _main: bool) -> Option<String> {
        if !past.ok || !FILE_TOOLS.contains(&past.tool.as_str()) {
            return None;
        }
        let args = json::parse(&past.args).ok()?;
        let path = absolute(ctx.root, args.get("path").and_then(Value::as_str)?);
        let served = |bundle: &Bundle| Some((bundle.language, bundle.extension(&path)?));
        let (language, extension) = self.bundles.iter().find_map(served)?;
        self.touched.touch(language, extension);
        None
    }
}

#[cfg(test)]
mod tests {
    use super::Touches;
    use crate::hooks::reminders::testing::{Bed, past};
    use crate::tools::lsp::bundle::testing::python;
    use crate::tools::lsp::bundle::{Touched, recommend};
    use sdk::Reminder;

    #[test]
    fn a_file_tool_of_any_agent_marks_its_language_and_tells_the_model_nothing() {
        let bed = Bed::default();
        let touches = Touches {
            touched: Touched::default(),
            bundles: vec![python()],
        };
        let ctx = bed.ctx();
        let quiet = [
            past("bash", r#"{"command":"cat a.py"}"#, true),
            past("read_file", r#"{"path":"a.py"}"#, false),
            past("read_file", r#"{"path":"README.md"}"#, true),
        ];
        for each in &quiet {
            assert_eq!(touches.after(&ctx, each, true), None);
        }
        let none = recommend(
            &touches.touched,
            &touches.bundles,
            &json::Value::Null,
            ("/home", &bed.disk),
        );
        assert!(none.is_none());
        let read = past("edit_file", r#"{"path":"src/tool.PYI"}"#, true);
        assert_eq!(touches.after(&ctx, &read, false), None);
        let offer = recommend(
            &touches.touched,
            &touches.bundles,
            &json::Value::Null,
            ("/home", &bed.disk),
        );
        assert_eq!(offer.map(|offer| offer.extension), Some(".pyi".to_string()));
        assert!(bed.screen.notes().is_empty());
    }
}
