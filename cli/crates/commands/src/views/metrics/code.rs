use super::git::Git;
use json::Value;

pub const SMELLS: &str = "smells";
pub const VULNERABILITIES: &str = "vulnerabilities";

pub type Fetch<'a> = dyn Fn(&str, &str) -> Result<String, String> + 'a;

#[derive(Debug, Clone, PartialEq)]
pub enum Measured {
    Unset,
    Found(f64),
    Failed(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Quality {
    pub lines: u64,
    pub smells: Measured,
    pub vulnerabilities: Measured,
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

pub fn reached<'a>(value: &'a Value, dotted: &str) -> Option<&'a Value> {
    dotted.split('.').try_fold(value, |inside, step| {
        let at = step.parse::<usize>().ok();
        let listed = inside.as_array().zip(at);
        match listed {
            Some((items, at)) => items.get(at),
            None => inside.get(step),
        }
    })
}

fn number(value: &Value) -> Option<f64> {
    value
        .as_f64()
        .or_else(|| value.as_str().and_then(|text| text.trim().parse().ok()))
}

pub fn measure(settings: Option<&Value>, key: &str, fetch: &Fetch) -> Measured {
    let Some(asked) = settings.and_then(|settings| settings.get(key)) else {
        return Measured::Unset;
    };
    let (service, path, field) = (
        text(asked, "service"),
        text(asked, "path"),
        text(asked, "field"),
    );
    if service.is_empty() || !path.starts_with('/') || field.is_empty() {
        return Measured::Failed(format!(
            "metrics.{key} needs a service, a path starting with / and a field"
        ));
    }
    let body = match fetch(service, path).and_then(|body| json::parse(&body)) {
        Ok(body) => body,
        Err(problem) => return Measured::Failed(problem),
    };
    match reached(&body, field).and_then(number) {
        Some(found) => Measured::Found(found),
        None => Measured::Failed(format!("{service} answered without a number at {field}")),
    }
}

pub fn lines(git: &Git) -> u64 {
    let count = |folder: &String| {
        let counted = git
            .run(folder, "git grep -I -c '' -- .")
            .unwrap_or_default();
        let each = counted.lines().filter_map(|line| line.rsplit_once(':'));
        each.filter_map(|(_, count)| count.trim().parse::<u64>().ok())
            .sum::<u64>()
    };
    git.repositories().iter().map(count).sum()
}

pub fn density(count: f64, lines: u64) -> Option<f64> {
    (lines > 0).then(|| count * 1000.0 / lines as f64)
}

#[cfg(test)]
mod tests;
