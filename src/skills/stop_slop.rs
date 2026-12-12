use sdk::Skill;

const INSTRUCTIONS: &str = "Write or revise prose so it reads as written by a person who knows the subject: a story, a spec, a pull request description, a README, a release note, a message. Adapted from stop-slop by Hardik Pandya (MIT License, Copyright (c) 2025 Hardik Pandya).

The rules hold in every language; write in the language the reader reads, with that language's own fillers in place of the English examples.

1. Start with the point. Cut openers that announce it: \"Here's the thing\", \"It turns out\", \"The truth is\", \"Let me be clear\", \"It's worth noting\", \"When it comes to\", \"At the end of the day\".
2. Cut emphasis that adds no meaning: \"Full stop.\", \"Let that sink in.\", \"Make no mistake\", \"This matters because\". Cut softeners and intensifiers: really, just, simply, actually, truly, genuinely, honestly, fundamentally, importantly, crucially.
3. State the claim directly. Avoid the staged contrast: \"Not X. Y.\", \"X isn't the problem, Y is\", \"The question isn't X, it's Y\", \"not just X but also Y\", \"stops being X and starts being Y\". Say Y.
4. Name the specific thing. Replace \"The implications are significant\", \"The reasons are structural\" or \"The stakes are high\" with the implication, the reason, the stake. Drop \"every\", \"always\" and \"never\" unless they are literally true.
5. Give each sentence an actor. Prefer the active voice; an object does not decide, realise or emerge, a person or a program does.
6. Use plain words over jargon: handle instead of navigate, explain instead of unpack, analysis instead of deep dive, next instead of moving forward.
7. Do not narrate the text: no \"In this section we'll\", \"Let me walk you through\", \"As we'll see\", \"Spoiler:\".
8. Vary rhythm. Mix sentence lengths, prefer two items to a reflexive three, and do not end every paragraph on a punchy one-liner or a quotable line. No em dashes.
9. Trust the reader. No hand-holding, no repeated summary of what was just said, no closing recap.

Facts stay as they are: do not drop a number, a caveat, a name or a condition to make a sentence shorter. Code, commands, identifiers and quoted text are not prose and stay untouched.

Before you deliver, read the text once against the list and rate it from 1 to 10 on directness, rhythm, trust in the reader, sounding human and density. Below 35 of 50, revise and rate again. Report the text, not the scores, unless asked.";

pub struct StopSlop;

impl Skill for StopSlop {
    fn name(&self) -> &'static str {
        "stop-slop"
    }

    fn description(&self) -> &'static str {
        "Write or revise prose (story, spec, pull request, README, message) without the predictable patterns of machine-written text."
    }

    fn instructions(&self) -> &'static str {
        INSTRUCTIONS
    }
}

#[cfg(test)]
mod tests {
    use super::StopSlop;
    use sdk::Skill;

    #[test]
    fn credits_the_original_and_keeps_facts_out_of_the_cuts() {
        let instructions = StopSlop.instructions();
        assert_eq!(StopSlop.name(), "stop-slop");
        assert!(instructions.contains("Hardik Pandya (MIT License"));
        assert!(instructions.contains("do not drop a number, a caveat"));
    }
}
