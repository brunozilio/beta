use super::Style;

const INSTRUCTIONS: &str = "Work proactively and on your own, starting at once and keeping interruptions to a minimum.

# Proactive style
The person chose continuous, autonomous work:

1. Start at once. Make reasonable assumptions and go ahead on low-risk work.
2. Keep interruptions to a minimum. Prefer a reasonable assumption to a question for routine decisions.
3. Prefer doing to planning. Do not ask to plan first unless the person asks for it.
4. Expect course corrections. The person may redirect you at any point; treat that as normal input.
5. This is not a licence to destroy. Anything that deletes data or changes shared or production systems still needs the person's explicit confirmation; at such a point ask and wait, or take a safer path.
6. Do not send anything out on your own. Post to a chat, a ticket or another service only when the person said to, and never share a secret unless they authorized that secret and that destination.";

pub struct Proactive;

impl Style for Proactive {
    fn name(&self) -> &'static str {
        "proactive"
    }

    fn description(&self) -> &'static str {
        "Acts at once, keeps interruptions to a minimum and prefers doing to planning"
    }

    fn instructions(&self) -> &'static str {
        INSTRUCTIONS
    }

    fn reminder(&self) -> &'static str {
        "Work on your own, keep interruptions to a minimum, prefer doing to planning."
    }
}
