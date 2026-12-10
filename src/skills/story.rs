use sdk::Skill;

const INSTRUCTIONS: &str = "Write one user story with the person who owns the product, from the intent to a story in the tracker with its acceptance criteria and attachments, and stop for approval before creating it. Do not write code and do not write the spec.

1. Intent first. Before any draft, know: who the story is for, what they cannot do today, why it matters now, and how the person will know it worked. Ask with ask_user for whatever is missing, a few questions at a time, and never fill a gap with a guess. When the person gives an existing task id instead, read it from the tracker and improve that story rather than writing a new one.
2. Gather what the person brings: read every link they give (designs, wiki pages, documents) through the connectors when those services are connected, look at the images they paste (each one is also saved in the workspace, at the path the note with the message gives, and can be attached like any file), and keep a list of the files they want attached (a path in the workspace for each) and of the links to keep on the story.
3. Learn the tracker. Call connector_get with no arguments to see the connected services and read the tracker's description. Ask for the project when you do not know it. Read the fields its story type needs and whether it has a field of its own for acceptance criteria, and read two or three recent stories of the project to follow the team's language and format.
4. Write the draft in `.beta/stories/<short-name>.md` in the workspace (first `.beta/.gitignore` holding the one line `*`, when it is not there), in the language the team's stories use, with these sections in this order:
   - Title: short, starting with a verb.
   - Story: As a <who>, I want <what>, so that <why>. One persona and one capability.
   - Context: the intent in two or three sentences and what is known about the problem.
   - Acceptance criteria: numbered, each one Given, When, Then, one behaviour each, with numbers instead of vague words (fast, easy, friendly), covering the failure paths, the empty and limit cases, and who may and may not do it.
   - Out of scope: what this story does not do.
   - Designs and attachments: each link with what it shows, and each file to attach.
   - Dependencies: other stories, teams or services it waits on.
   - Open questions: what only a person can answer.
5. Check the draft before showing it: independent, negotiable, valuable, estimable, small enough for one iteration, testable. A story too large is split into stories that each deliver value on their own; propose the split. End the file with `Ready: yes` only when every criterion is testable and no question is open, otherwise `Ready: no` and why.
6. Show the story and ask for approval with ask_user, passing `gate` story, `task` (the key, or the short name while there is none) and the file as `evidence`. Change what the person asks and ask again. Nothing goes to the tracker before this approval.
7. After approval, create the story in the tracker the way its description says (or update the task you read in step 1): the acceptance criteria go in their own field when the project has one, otherwise in the description under their heading. Add each link to the story as the description says, and send each file with connector_attach. Write the key in the file next to the title, and add a comment to the story with who approved it and when, from the audit trail.
8. With no tracker connected, or when a call fails, say why, leave the file for the person and say what is left to do by hand.
9. Report the key and address of the story, the attachments sent, the links added and any open question. The story is ready for the task skill only when it says `Ready: yes`.";

pub struct Story;

impl Skill for Story {
    fn name(&self) -> &'static str {
        "story"
    }

    fn description(&self) -> &'static str {
        "Write a user story with the person who owns the product: intent, story, acceptance criteria and attachments, then create it in the tracker after approval."
    }

    fn instructions(&self) -> &'static str {
        INSTRUCTIONS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_for_the_intent_first_and_creates_nothing_before_approval() {
        let said = Story.instructions();
        assert!(said.find("Intent first") < said.find("Write the draft"));
        assert!(said.contains("Given, When, Then"));
        assert!(said.contains("Nothing goes to the tracker before this approval"));
        assert!(said.contains("connector_attach"));
    }
}
