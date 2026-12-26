use json::Value;
use json::schema::{Schema, required};
use sdk::{Front, Question, Tool, ToolCtx};
use toolbox::drawing::{DECISIONS, Decision, OPTIONS, TOOL, read};

pub struct DrawScreen;

const UNATTENDED: &str = "no one can pick in this run; decide how the screen looks on your own, say what you assumed, and carry on";
const SETTLED: &str = "there is nothing to pick: every decision has a single option; give at least one decision two or three";
const UNANSWERED: &str =
    "the person picked nothing; go on with your best judgement or stop and say what you need";
const BUILD: &str = "Write the plan for this screen: name each pick in it, and say that the screen is built to match what you drew. A later message of the person such as `Name: Option` changes that pick.";
const REDRAW: &str = "Answer what they ask by drawing again with DrawScreen: the whole screen, each decision already picked with that option alone, and the others with new options. If they ask for something that is no drawing, do that instead.";

fn idea() -> Schema {
    Schema::Object(vec![
        required(
            "name",
            Schema::String,
            "The option in one to three words, such as By status",
        ),
        required(
            "html",
            Schema::String,
            "The HTML that takes the place of the decision in screen",
        ),
    ])
}

fn decision() -> Schema {
    Schema::Object(vec![
        required(
            "name",
            Schema::String,
            "What is decided, in one or two words, such as List",
        ),
        required(
            "options",
            Schema::List(Box::new(idea()), 1, OPTIONS),
            "Two or three options that differ in structure, the one you recommend first; one alone for a decision already picked",
        ),
    ])
}

impl Tool for DrawScreen {
    fn name(&self) -> &'static str {
        TOOL
    }

    fn description(&self) -> &'static str {
        "Draw a screen by hand with the person while you plan a task that changes what they see, only when Prototype is not offered or told you it cannot run the project: they get each decision as pictures side by side, pick one, and the last pick shows the whole screen. Read the project's own styles, tokens and components first, so the drawing looks like the real product, and fill it with realistic data in the person's language. Pass the page once in screen, its styles in one <style>, with {{Name}} where the options of the decision called Name go; each option is only the part that changes. Plain HTML, CSS and SVG alone: no script, form, link or anything from the network, and pictures drawn as SVG. It is for screens of the product alone, never to lay out a document such as a README or to redraw a picture that exists. Keep to the few decisions that matter and leave them out of your reply: the person sees them drawn. It answers with what they picked or with another idea they ask for."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![
            required(
                "screen",
                Schema::String,
                "The whole page as it would look, with {{Name}} where each decision goes",
            ),
            required(
                "width",
                Schema::Integer,
                "The width it is drawn for in pixels, such as 1280, or 390 for a phone",
            ),
            required(
                "height",
                Schema::Integer,
                "The height that shows all of it, such as 800",
            ),
            required(
                "decisions",
                Schema::List(Box::new(decision()), 1, DECISIONS),
                "What the person decides, the largest first",
            ),
        ])
    }

    fn read_only(&self) -> bool {
        true
    }

    fn one_at_a_time(&self) -> bool {
        true
    }

    fn main_only(&self) -> bool {
        true
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let drawing = read(input)?;
        settles(ctx.front, &drawing.decisions)?;
        picked(
            (ctx.front, self.name()),
            &drawing.decisions,
            (BUILD, REDRAW),
        )
    }
}

pub fn settles(front: &dyn Front, decisions: &[Decision]) -> Result<(), String> {
    if !decisions.iter().any(Decision::open) {
        return Err(SETTLED.into());
    }
    match front.attended() {
        true => Ok(()),
        false => Err(UNATTENDED.into()),
    }
}

pub fn picked(
    (front, tool): (&dyn Front, &str),
    decisions: &[Decision],
    next: (&str, &str),
) -> Result<String, String> {
    let open: Vec<&Decision> = decisions.iter().filter(|each| each.open()).collect();
    let named = |each: &&Decision| -> Vec<(String, String)> {
        let options = each.options.iter();
        options
            .map(|idea| (idea.name.clone(), String::new()))
            .collect()
    };
    let choices: Vec<_> = open.iter().map(named).collect();
    let questions: Vec<Question> = open
        .iter()
        .zip(&choices)
        .map(|(each, choices)| Question {
            header: &each.name,
            text: &each.name,
            choices,
            multi: false,
        })
        .collect();
    let answers = front.ask_from(tool, &questions);
    let answers = answers.unwrap_or_default();
    told(decisions, &answers, next)
}

fn told(
    decisions: &[Decision],
    answers: &[Vec<String>],
    (build, redraw): (&str, &str),
) -> Result<String, String> {
    if answers.iter().all(Vec::is_empty) {
        return Err(UNANSWERED.into());
    }
    let open = decisions.iter().filter(|each| each.open()).count();
    let (answers, trades) = answers.split_at(open.min(answers.len()));
    let mut answers = answers.iter();
    let (mut picked, mut asked) = (Vec::new(), Vec::new());
    let mut left = false;
    for decision in decisions {
        if !decision.open() {
            let traded = trades.iter().find_map(|trade| match trade.as_slice() {
                [name, option] if *name == decision.name => Some(option),
                _ => None,
            });
            let first = decision.options.first().map(|idea| &idea.name);
            let pick = traded.or(first).map_or("", String::as_str);
            picked.push(format!("{}: {pick}", decision.name));
            continue;
        }
        let given = answers.next().cloned().unwrap_or_default();
        let offered = |pick: &String| decision.options.iter().any(|idea| idea.name == *pick);
        let (own, other): (Vec<String>, Vec<String>) = given.into_iter().partition(offered);
        left |= own.is_empty();
        picked.extend(own.first().map(|pick| format!("{}: {pick}", decision.name)));
        asked.extend(other);
    }
    let picked = match picked.is_empty() {
        true => "The person picked nothing yet.".to_string(),
        false => format!("The person picked:\n{}", picked.join("\n")),
    };
    Ok(match (asked.is_empty(), left) {
        (true, false) => format!("{picked}\n\n{build}"),
        (true, true) => format!("{picked}\n\nThe rest is yours to decide. {build}"),
        (false, _) => format!(
            "{picked}\n\nThey ask for something else:\n{}\n\n{redraw}",
            asked.join("\n")
        ),
    })
}

#[cfg(test)]
mod tests;
