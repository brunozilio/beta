use super::summary::summary;
use super::transcript::{instructions, prompt};
use sdk::{Message, Role};

const CANCELLED: &str =
    "the compaction was cancelled and the conversation is unchanged; run /compact to try again";

pub type Summarizer<'s> = dyn FnMut(&[Message], &str) -> Result<String, String> + 's;

#[derive(Clone, Copy)]
pub struct Plan<'a> {
    pub keep: u64,
    pub budget: u64,
    pub focus: Option<&'a str>,
    pub shared: bool,
    pub cancelled: &'a dyn Fn() -> bool,
}

pub fn summarized(
    messages: &[Message],
    plan: &Plan,
    ask: &mut Summarizer,
) -> Result<Option<(usize, String)>, String> {
    let Some(cut) = cut(messages, plan.keep) else {
        return Ok(None);
    };
    let summary = asked(&messages[..cut], plan, ask)?;
    Ok(Some((cut, summary)))
}

fn cut(messages: &[Message], keep: u64) -> Option<usize> {
    let mut kept = 0;
    let mut cut = None;
    for (at, message) in messages.iter().enumerate().rev() {
        kept += sdk::estimate(std::slice::from_ref(message));
        if kept > keep && cut.is_some() {
            break;
        }
        if message.role == Role::Assistant && at > 0 {
            cut = Some(at);
        }
    }
    cut
}

fn going(plan: &Plan) -> Result<(), String> {
    if (plan.cancelled)() {
        return Err(CANCELLED.to_string());
    }
    Ok(())
}

fn asked(older: &[Message], plan: &Plan, ask: &mut Summarizer) -> Result<String, String> {
    going(plan)?;
    let first = if plan.shared {
        ask(older, &instructions(plan.focus))
    } else {
        ask(&[], &prompt(older, plan.budget, plan.focus))
    };
    going(plan)?;
    let problem = match first.map(|reply| summary(&reply)) {
        Ok(Ok(summary)) => return Ok(summary),
        Ok(Err(problem)) => Some(problem),
        Err(_) if plan.shared => None,
        Err(refusal) => return Err(refusal),
    };
    let transcript = prompt(older, plan.budget, plan.focus);
    let again = match problem {
        Some(problem) => format!(
            "{transcript}\n\nYour previous reply was rejected: {problem}. Write the whole summary again, complete, inside <summary></summary>."
        ),
        None => transcript,
    };
    summary(&ask(&[], &again)?).map_err(|problem| {
        format!("the conversation could not be compacted: {problem}; try /compact again")
    })
}

#[cfg(test)]
mod tests;
