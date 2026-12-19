use words::tr;

const GIT: &str = "git";
const CLONE: &str = "clone";
const WILDCARDS: [char; 2] = ['*', '?'];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wanted {
    pub owner: String,
    pub pattern: String,
}

impl Wanted {
    pub fn many(&self) -> bool {
        self.pattern.contains(WILDCARDS)
    }
}

pub fn asked(args: &[String]) -> Result<Option<Wanted>, String> {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words.as_slice() {
        [GIT, CLONE, target] => wanted(target).map(Some),
        [GIT, ..] => Err(usage()),
        _ => Ok(None),
    }
}

fn wanted(target: &str) -> Result<Wanted, String> {
    let (owner, pattern) = target.split_once('/').ok_or_else(usage)?;
    let wanted = Wanted {
        owner: owner.to_string(),
        pattern: pattern.to_string(),
    };
    named(owner)?;
    if !wanted.many() {
        named(pattern)?;
    }
    Ok(wanted)
}

pub fn named(name: &str) -> Result<(), String> {
    let allowed = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_');
    match !name.is_empty() && name.chars().all(allowed) {
        true => Ok(()),
        false => Err(tr!(
            "{} is not a GitHub name; use letters, digits, '.', '-' and '_'",
            name
        )),
    }
}

fn usage() -> String {
    tr!(
        "use {} git clone <owner>/<repository>, where * in the repository matches any text",
        sys::brand::name()
    )
}

#[cfg(test)]
mod tests;
