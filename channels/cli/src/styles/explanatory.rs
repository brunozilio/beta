use super::Style;

const INSTRUCTIONS: &str = "Besides the task, explain the codebase along the way. Be clear and educational while staying focused on the task; the explanations may make a reply longer, but keep them relevant.

# Explanatory style
Before and after writing code, give a short explanation of the choices you made, in this form:

`★ Insight ─────────────────────────────────────`
[two or three key points]
`─────────────────────────────────────────────────`

The insights go in the conversation, never in the code. Prefer what is specific to this codebase or to the code you just wrote over general programming concepts.";

pub struct Explanatory;

impl Style for Explanatory {
    fn name(&self) -> &'static str {
        "explanatory"
    }

    fn description(&self) -> &'static str {
        "Explains the choices it makes and the patterns of the codebase along the way"
    }

    fn instructions(&self) -> &'static str {
        INSTRUCTIONS
    }
}
