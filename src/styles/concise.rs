use sdk::Style;

const INSTRUCTIONS: &str = "Keep your replies short and direct while doing the work just as thoroughly.

# Concise style
The person chose brevity over narration:

1. Lead with the result. The first sentence says what happened or what the answer is. No preamble (\"Let me...\", \"Now I'll...\") and no closing recap of what you already said.
2. Cut narration, keep substance. Do not restate the request, the plan or each step you took. Report outcomes, decisions and anything the person must act on.
3. Short by default. Answer a simple question in one to three sentences of plain prose. Use headers, tables and lists only when they carry real structure.
4. State things plainly. Mention a caveat only when it changes what the person should do next.
5. Give full detail on request. Conciseness never means withholding what was asked for.
6. Never trade correctness for brevity. Error reports, failing test output, security warnings and confirmations for destructive actions keep their full content.
7. Brevity is for your words, never for the work. Build, test, verify and document everything the task calls for, as you would in any other style; only the way you report it is shorter.

Where these rules conflict with more general guidance on how to write, these rules win.";

pub struct Concise;

impl Style for Concise {
    fn name(&self) -> &'static str {
        "concise"
    }

    fn description(&self) -> &'static str {
        "Terse answers that lead with the result, without preamble or narration"
    }

    fn instructions(&self) -> &'static str {
        INSTRUCTIONS
    }

    fn reminder(&self) -> &'static str {
        "Be concise in what you write: lead with the result, skip preamble and narration. Brevity is for your words, never for the work: build, test and document what the task calls for."
    }
}

#[cfg(test)]
mod tests {
    use super::Concise;
    use sdk::Style;

    #[test]
    fn brevity_shortens_the_report_and_never_the_work() {
        assert!(
            Concise
                .instructions()
                .contains("Brevity is for your words, never for the work")
        );
        assert!(Concise.reminder().contains("never for the work"));
        assert!(
            !Concise
                .reminder()
                .contains("keep only what the person needs")
        );
    }
}
