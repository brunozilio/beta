use sdk::{Front, Question};

pub const BYPASS: &str = "Yes, and switch to bypass permissions for this session";
pub const MANUAL: &str = "Yes, manually approve edits";
pub const PLAN: &str = "Plan";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Bypass,
    Manual,
    Edited(String),
    Change(String),
    Dismissed,
}

fn choices() -> [(String, String); 2] {
    [BYPASS, MANUAL].map(|label| (label.to_string(), String::new()))
}

pub fn review(front: &dyn Front, pages: &[(String, String)]) -> Verdict {
    let choices = choices();
    let asked: Vec<Question> = pages
        .iter()
        .map(|(name, text)| Question {
            header: if name.is_empty() { PLAN } else { name },
            text,
            choices: &choices,
            multi: false,
        })
        .collect();
    let picked = front.ask(&asked).unwrap_or_default();
    let first: Vec<&str> = picked
        .first()
        .map(|each| each.iter().map(String::as_str).collect())
        .unwrap_or_default();
    match (first.first().copied(), first.get(1)) {
        (Some(BYPASS), _) => Verdict::Bypass,
        (Some(MANUAL), Some(plan)) if !plan.trim().is_empty() => Verdict::Edited(plan.to_string()),
        (Some(MANUAL), _) => Verdict::Manual,
        (Some(typed), _) if !typed.trim().is_empty() => Verdict::Change(typed.trim().to_string()),
        _ => Verdict::Dismissed,
    }
}

pub fn pages(questions: &[Question]) -> Option<Vec<(String, String)>> {
    let review = choices();
    let reviewing = !questions.is_empty()
        && questions
            .iter()
            .all(|question| !question.multi && question.choices == review);
    reviewing.then(|| {
        questions
            .iter()
            .map(|question| match question.header {
                PLAN => (String::new(), question.text.to_string()),
                name => (name.to_string(), question.text.to_string()),
            })
            .collect()
    })
}

pub fn answer(verdict: &Verdict) -> Option<Vec<Vec<String>>> {
    let said = match verdict {
        Verdict::Bypass => BYPASS.to_string(),
        Verdict::Manual => MANUAL.to_string(),
        Verdict::Edited(plan) => return Some(vec![vec![MANUAL.to_string(), plan.clone()]]),
        Verdict::Change(asked) => asked.clone(),
        Verdict::Dismissed => return None,
    };
    Some(vec![vec![said]])
}

#[cfg(test)]
mod tests;
