use crate::audit::{listed, timed};
use crate::web::asked;

const EDGES: usize = 121;
const LONGEST: usize = 256;
pub const NONE: &str = "-";
pub const FACETS: [&str; 4] = ["who", "squad", "account", "model"];

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Filter {
    pub parts: [String; 4],
    pub since: Option<i64>,
    pub until: Option<i64>,
    pub edges: Vec<i64>,
    pub tasks: bool,
    pub work: bool,
}

fn plain(query: &str, name: &str) -> Result<String, String> {
    let given = asked(query, name).unwrap_or_default();
    let fits = given.chars().count() <= LONGEST && !given.chars().any(char::is_control);
    fits.then_some(given).ok_or_else(|| {
        format!("the usage filter `{name}` is too long or holds a control character; choose it again from the list")
    })
}

impl Filter {
    pub fn asked(query: &str) -> Result<Filter, String> {
        let [who, squad, account, model] = FACETS.map(|name| plain(query, name));
        Ok(Filter {
            parts: [who?, squad?, account?, model?],
            since: timed(query, "since")?,
            until: timed(query, "until")?,
            edges: listed(query, "edges", EDGES)?,
            tasks: asked(query, "tasks").as_deref() == Some("1"),
            work: asked(query, "work").as_deref() == Some("1"),
        })
    }

    pub fn dated(&self, at: i64) -> bool {
        self.since.is_none_or(|since| at >= since) && self.until.is_none_or(|until| at < until)
    }

    pub fn missed(&self, given: &[String; 4]) -> [bool; 4] {
        std::array::from_fn(|at| !self.parts[at].is_empty() && self.parts[at] != given[at])
    }
}

#[cfg(test)]
mod tests;
