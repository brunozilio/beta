use super::view::Entry;
use crate::web::asked;

const OUTCOMES: [&str; 3] = ["done", "refused", "failed"];
const LONGEST: usize = 256;
const DIGITS: usize = 15;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum By {
    #[default]
    Anyone,
    People,
    Agents,
}

impl By {
    fn named(given: &str) -> Result<By, String> {
        match given {
            "" => Ok(By::Anyone),
            "people" => Ok(By::People),
            "agents" => Ok(By::Agents),
            _ => Err("the audit filter `by` is people or agents".to_string()),
        }
    }

    pub fn holds(self, own: bool, agent: bool) -> bool {
        match self {
            By::Anyone => true,
            By::People => !own && !agent,
            By::Agents => agent,
        }
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Filter {
    pub words: String,
    pub who: String,
    pub did: String,
    pub via: String,
    pub outcome: String,
    pub since: Option<i64>,
    pub until: Option<i64>,
    pub by: By,
}

fn plain(query: &str, name: &str) -> Result<String, String> {
    let given = asked(query, name).unwrap_or_default();
    let fits = given.chars().count() <= LONGEST && !given.chars().any(char::is_control);
    match fits {
        true => Ok(given.trim().to_string()),
        false => Err(format!(
            "the audit filter `{name}` is too long or holds a control character; choose it again from the list"
        )),
    }
}

fn untimed(name: &str) -> String {
    format!("the filter `{name}` is not a time in milliseconds; pick the period again")
}

pub fn instant(query: &str, name: &str) -> Result<Option<i64>, String> {
    let given = asked(query, name).unwrap_or_default();
    if given.is_empty() {
        return Ok(None);
    }
    let digits = given.len() <= DIGITS && given.bytes().all(|byte| byte.is_ascii_digit());
    match digits.then(|| given.parse().ok()).flatten() {
        Some(at) => Ok(Some(at)),
        None => Err(untimed(name)),
    }
}

pub fn listed(query: &str, name: &str, most: usize) -> Result<Vec<i64>, String> {
    let given = asked(query, name).unwrap_or_default();
    let each = |at: &str| {
        let digits = at.len() <= DIGITS && at.bytes().all(|byte| byte.is_ascii_digit());
        digits.then(|| at.parse().ok()).flatten()
    };
    let parts = given.split(',').filter(|part| !part.is_empty());
    let times: Option<Vec<i64>> = parts.map(each).collect();
    let fits = times.filter(|times| times.len() <= most && times.is_sorted());
    fits.ok_or_else(|| untimed(name))
}

impl Filter {
    pub fn asked(query: &str) -> Result<Filter, String> {
        let outcome = plain(query, "outcome")?;
        if !outcome.is_empty() && !OUTCOMES.contains(&outcome.as_str()) {
            return Err("the audit filter `outcome` is done, refused or failed".to_string());
        }
        let via = plain(query, "via")?;
        if !via.bytes().all(|byte| byte.is_ascii_lowercase()) {
            return Err("the audit filter `via` is a way in such as web or terminal".to_string());
        }
        Ok(Filter {
            words: plain(query, "q")?.to_lowercase(),
            who: plain(query, "who")?,
            did: plain(query, "did")?,
            via,
            outcome,
            since: instant(query, "since")?,
            until: instant(query, "until")?,
            by: By::named(&plain(query, "by")?)?,
        })
    }

    pub fn holds(&self, entry: &Entry) -> bool {
        let same = |wanted: &str, given: &str| wanted.is_empty() || wanted == given;
        let after = self.since.is_none_or(|since| entry.at >= since);
        let before = self.until.is_none_or(|until| entry.at < until);
        same(&self.who, &entry.who)
            && same(&self.did, &entry.did)
            && same(&self.via, &entry.via)
            && same(&self.outcome, entry.outcome)
            && after
            && before
            && self.by.holds(entry.own(), entry.agent())
            && entry.searched(&self.words)
    }
}

#[cfg(test)]
mod tests;
