use crate::card::Card;
use crate::resuming::plan_to_judge;
use crate::value::{figure, object, set, string, text, whole, within};
use json::Value;

pub const FIELD: &str = "risk";
const NAMES: [&str; 4] = ["context", "iteration", "review", "rollout"];
const LETTERS: [&str; 4] = ["C", "I", "R", "K"];
const ROLLOUT: usize = 3;
const MOST: u64 = 3;
const DISCOVERY: &str = "DD6:";
const DIMENSIONS: [&str; 6] = ["I", "D", "S", "T", "P", "B"];
const DOMAIN: &str = "D3";
const OUTCOME: &str = "T3";
const PIPELINES: [&str; 3] = ["/.github/workflows/", "/.github/actions/", "/.circleci/"];
const CONFIGURED: [&str; 3] = ["gitlab-ci", "azure-pipelines", "bitbucket-pipelines"];
const JENKINS: &str = "jenkinsfile";
const MIGRATIONS: [&str; 3] = ["migrations", "migration", "migrate"];
const SCHEMAS: [&str; 2] = ["schema", "structure"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Policy {
    Autonomous,
    Guided,
    DraftFirst,
    Supervised,
    Blocked,
}

impl Policy {
    pub fn name(self) -> &'static str {
        match self {
            Policy::Autonomous => "autonomous",
            Policy::Guided => "guided",
            Policy::DraftFirst => "draft-first",
            Policy::Supervised => "supervised",
            Policy::Blocked => "blocked",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Risk {
    scores: [u64; 4],
    most: u64,
    why: String,
}

fn migrates(script: &str) -> bool {
    let numbered = |name: &str| name.starts_with(|first: char| first.is_ascii_digit());
    let versioned = script.strip_prefix(['v', 'u', 'b']).is_some_and(numbered);
    let mut words = script.split(|each: char| !each.is_ascii_alphanumeric());
    numbered(script)
        || versioned && script.contains("__")
        || script.starts_with("r__")
        || words.any(|word| MIGRATIONS.contains(&word) || SCHEMAS.contains(&word))
}

fn builds(path: &str, name: &str) -> bool {
    let folder = |each: &str| CONFIGURED.contains(&each.trim_start_matches('.'));
    let whole = |rest: &str| rest.is_empty() || rest.starts_with(['-', '_']);
    let part = |part: &str| {
        let mut rests = CONFIGURED.iter().filter_map(|each| part.strip_prefix(each));
        rests.any(whole)
    };
    let configured = [".yml", ".yaml"].iter().any(|end| name.ends_with(end))
        && (name.split('.').any(part) || path.split('/').any(folder));
    let script = !name.contains('.') || name.ends_with(".groovy");
    let jenkins = name.split('.').any(|part| part == JENKINS) && !name.ends_with(".md")
        || script && name.starts_with(JENKINS);
    configured || jenkins || PIPELINES.iter().any(|each| path.contains(each))
}

fn guarded(path: &str) -> bool {
    let path = format!("/{}", path.trim_matches('"').to_lowercase());
    let (folders, name) = path.rsplit_once('/').unwrap_or(("", &path));
    builds(&path, name)
        || name.strip_suffix(".sql").is_some_and(migrates)
        || folders.split('/').any(|each| MIGRATIONS.contains(&each))
}

impl Risk {
    pub fn read(given: &Value, why: String) -> Option<Risk> {
        let score = |name: &str| {
            let score = whole(given, name).and_then(|score| u64::try_from(score).ok())?;
            (1..=MOST).contains(&score).then_some(score)
        };
        let [context, iteration, review, rollout] = NAMES.map(score);
        let scores = [context?, iteration?, review?, rollout?];
        let most = scores.iter().sum();
        Some(Risk { scores, most, why })
    }

    pub fn joined(self, other: Risk) -> Risk {
        let (most, why) = match other.most > self.most {
            true => (other.most, other.why),
            false => (self.most, self.why),
        };
        let mut scores = self.scores;
        for (mine, theirs) in scores.iter_mut().zip(other.scores) {
            *mine = theirs.max(*mine);
        }
        Risk { scores, most, why }
    }

    pub fn over<'a>(mut self, mut paths: impl Iterator<Item = &'a String>) -> Risk {
        if paths.any(|path| guarded(path)) {
            self.scores[ROLLOUT] = MOST;
        }
        self
    }

    fn sum(&self) -> u64 {
        self.scores.iter().sum()
    }

    pub fn policy(&self) -> Policy {
        let [_, iteration, review, rollout] = self.scores;
        match self.sum() {
            12.. => Policy::Blocked,
            10.. => Policy::Supervised,
            _ if rollout == MOST => Policy::Supervised,
            _ if iteration == MOST || review == MOST => Policy::DraftFirst,
            ..=5 if review == 1 => Policy::Autonomous,
            _ => Policy::Guided,
        }
    }

    fn line(&self) -> String {
        let each = LETTERS.iter().zip(self.scores);
        let each: Vec<String> = each.map(|(name, score)| format!("{name}{score}")).collect();
        let named = self.policy().name();
        format!("{} = {}, {named}", each.join(" "), self.sum())
    }
}

fn complete(scores: &[&str]) -> bool {
    let scored = |name: &str| {
        let mut each = (1..=MOST).map(|score| format!("{name}{score}"));
        each.any(|score| scores.contains(&score.as_str()))
    };
    DIMENSIONS.into_iter().all(scored)
}

fn discovered(plan: &str) -> &'static str {
    let apart = |each: char| !each.is_ascii_alphanumeric();
    let lines = plan.lines().filter_map(|line| line.split_once(DISCOVERY));
    let lines = lines.map(|(_, scores)| scores.split(apart).collect());
    let lines: Vec<Vec<&str>> = lines.collect();
    let last = lines.iter().rfind(|scores| complete(scores)).cloned();
    let scores = last.unwrap_or_else(|| lines.concat());
    let marked = [(DOMAIN, "domain"), (OUTCOME, "outcome")];
    let marked = marked.into_iter().find(|(mark, _)| scores.contains(mark));
    marked.map_or("", |(_, name)| name)
}

pub fn judged(risk: Option<&Risk>, plan: &str) -> Value {
    let judge = discovered(plan);
    let Some(risk) = risk else {
        return object(vec![("needs", Value::Bool(true)), ("judge", string(judge))]);
    };
    let alone = risk.policy() == Policy::Autonomous && judge.is_empty();
    let mut fields: Vec<(&str, Value)> = NAMES.into_iter().zip(risk.scores.map(figure)).collect();
    fields.extend([
        ("sum", figure(risk.sum())),
        ("policy", string(risk.policy().name())),
        ("line", string(risk.line())),
        ("why", string(&risk.why)),
        ("judge", string(judge)),
        ("needs", Value::Bool(!alone)),
    ]);
    object(fields)
}

fn held(card: &Card) -> Option<&Value> {
    card.0.get("opinion").and_then(|opinion| opinion.get(FIELD))
}

pub fn frees(card: &Card) -> bool {
    let low = |risk: &Value| risk.get("needs") == Some(&Value::Bool(false));
    held(card).is_some_and(low) && discovered(&plan_to_judge(card)).is_empty()
}

pub fn rejudged(card: &mut Card) {
    let judge = discovered(&plan_to_judge(card));
    let opinion = within(&mut card.0, "opinion");
    if let Some(risk) = opinion.and_then(|opinion| within(opinion, FIELD)) {
        let low = text(risk, "policy") == Policy::Autonomous.name();
        set(risk, "judge", string(judge));
        set(risk, "needs", Value::Bool(!low || !judge.is_empty()));
    }
}

pub fn told(card: &Card) -> &str {
    held(card).map_or("", |risk| text(risk, "line"))
}

#[cfg(test)]
mod tests;
