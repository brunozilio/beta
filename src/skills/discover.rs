use sdk::Skill;
use std::sync::OnceLock;

const INSTRUCTIONS: &str = "Decide how much discovery a problem needs before its spec, on the DD6 scale, and run that discovery with the people who hold the answers. Do not write the story, the spec or code.

1. Get the intake: a task id in the tracker, a story, or what the person describes. Read it whole through ConnectorGet and ConnectorCall when the tracker is connected, with the pages and designs it links to. Read the code it would meet and the living descriptions `specs/<service>.md` of the specs repository, handing wide reading to the explore agent. When people are affected in production now, stop here and load the incident skill instead: an active incident is stabilized first, whatever its score.
2. Score the problem, not the solution, from 1 to 3 on each dimension, from what you read:
   - I, intent: 1 clear and ready for a spec; 2 the goal is understood but the specifics are not; 3 the person asking cannot yet say the outcome they want.
   - D, domain: 1 general engineering knowledge is enough; 2 business rules or technical patterns of this team; 3 specialist knowledge, such as security, compliance, money, performance or the science of the domain.
   - S, stakeholders: 1 one person or team defines the problem; 2 two or three must agree, such as product and engineering; 3 product, design, engineering, compliance and business must align.
   - T, testability: 1 an agent can verify the outcome with tests and commands; 2 some of it needs a person's judgement; 3 the outcome is subjective, such as the quality of a screen, and only a person can judge it.
   - P, precedent: 1 the same thing is done in this code already; 2 related work exists, with new aspects; 3 nothing like it was done here.
   - B, boundaries: 1 explicit in and out of scope; 2 the scope is known but its edges are fuzzy; 3 the scope itself is part of what must be discovered.
   When unsure between two scores, take the higher one: discovery skipped costs more than discovery done. Never lower a score to go faster or raise one to stall the work.
3. The depth comes from the sum:
   - Skip, 6 to 8, with I and B at 1 and no dimension at 3: no session and no approval; write the record with its DD6 section alone, end it with `Discovered: yes`, say the score and go to step 8's hand-over.
   - Focused, 9 to 11: one or two sessions of questions on the dimensions scored highest.
   - Structured, 12 to 14: two to four sessions in phases, intent, then scope, then risks, each with its exit criterion.
   - Iterative, 15 or more: four or more sessions, with hypotheses tested one at a time and a spike or prototype when P is 3; propose splitting the problem when the sessions show more than one.
   A sum of 6 to 8 that does not meet the Skip conditions is Focused. Whatever the depth, I at 3 makes intent the first question, B at 3 makes scope the first phase, D at 3 needs the domain expert in a session, S at 3 needs every stakeholder named and heard before the spec, and T at 3 needs the acceptance criteria agreed with the person who will judge them.
4. Write the record `{folder}/discovery/<task id or short name>.md` in the workspace (first `{folder}/.gitignore` holding the lines `/*`, `!/settings.json`, `!/hooks`, `!/skills` and `!/agents`, when it is missing or holds only `*`), with these sections in this order:
   - DD6: the line `DD6: I<n> D<n> S<n> T<n> P<n> B<n> = <sum>, <depth>`, then one sentence of reason for each score.
   - Stakeholders: each person or role who must be heard, and why.
   - Sessions: one entry per session, with its date, who took part, the questions, the answers and the decisions.
   - Hypotheses: what is assumed, how it was tested and what came out.
   - Findings for the spec: the intent, the scope in and out, the rules learned, the services and contracts found, the risks for rollout, and how the outcome will be verified.
   - Open questions: what only a person can answer.
5. Run each session in this conversation. Prepare its questions from the record and ask them with AskUserQuestion, a few at a time, each with the options you see and the one you recommend. When a stakeholder is not the person here, write the questions for them in the record and ask the person to bring the answers or a meeting's notes; never answer for someone absent. A spike reads or runs code in a worktree of its own and is thrown away; it changes no product branch.
6. After each session, score DD6 again from what was learned and write the new line under the old one with its reason: the depth goes down when the problem turned out simpler and up when it turned out harder.
7. Discovery ends when the depth's sessions are done, the findings answer intent, scope, rules, risks and verification, and no question that blocks the spec is open. End the record with `Discovered: yes` then, otherwise `Discovered: no` and what is missing.
8. Except at Skip, present the record with ExitPlanMode and change what the person asks until they approve it. When the tracker is connected, add the DD6 line and the record's findings to the task in a comment. Then hand over: to the story skill when the task has no testable criteria yet, otherwise to the spec skill.";

pub struct Discover;

impl Skill for Discover {
    fn name(&self) -> &'static str {
        "discover"
    }

    fn description(&self) -> &'static str {
        "Score how much discovery a problem needs on the DD6 scale and run those sessions before the spec."
    }

    fn instructions(&self) -> &'static str {
        static TEXT: OnceLock<String> = OnceLock::new();
        sys::brand::filled(&TEXT, INSTRUCTIONS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scores_six_dimensions_and_maps_the_sum_to_a_depth() {
        assert_eq!(Discover.name(), "discover");
        let said = Discover.instructions();
        assert!(said.contains("DD6: I<n> D<n> S<n> T<n> P<n> B<n> = <sum>, <depth>"));
        for depth in [
            "Skip, 6 to 8",
            "Focused, 9 to 11",
            "Structured, 12 to 14",
            "Iterative, 15 or more",
        ] {
            assert!(said.contains(depth), "{depth}");
        }
        assert!(said.contains("A sum of 6 to 8 that does not meet the Skip conditions is Focused"));
    }

    #[test]
    fn stabilizes_an_incident_first_and_rescores_after_each_session() {
        let said = Discover.instructions();
        assert!(said.contains("load the incident skill instead"));
        assert!(said.contains("score DD6 again"));
        assert!(said.contains("never answer for someone absent"));
        assert!(said.contains("Discovered: yes"));
        assert!(said.find("score DD6 again") < said.find("ExitPlanMode"));
    }
}
