use sys::tr;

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
mod tests {
    use super::*;

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_string).collect()
    }

    #[test]
    fn other_arguments_are_not_a_clone() {
        assert_eq!(asked(&words("-p hello")), Ok(None));
        assert_eq!(asked(&[]), Ok(None));
    }

    #[test]
    fn a_clone_takes_the_owner_and_the_pattern() {
        let wanted = asked(&words("git clone brunozilio/big-*"))
            .unwrap()
            .unwrap();
        assert_eq!(wanted.owner, "brunozilio");
        assert_eq!(wanted.pattern, "big-*");
        assert!(wanted.many());
    }

    #[test]
    fn a_name_without_wildcards_is_one_repository() {
        let wanted = asked(&words("git clone brunozilio/beta")).unwrap().unwrap();
        assert!(!wanted.many());
    }

    #[test]
    fn git_without_a_proper_clone_is_refused_with_the_usage() {
        for line in [
            "git",
            "git pull",
            "git clone",
            "git clone big-*",
            "git clone a/b c",
        ] {
            let refused = asked(&words(line)).unwrap_err();
            assert!(refused.contains("git clone <owner>/<repository>"), "{line}");
        }
    }

    #[test]
    fn names_that_could_reach_the_shell_are_refused() {
        for target in ["a;rm/b", "a/b$(x)", "a/b c", "/big-*", "a/"] {
            assert!(wanted(target).is_err(), "{target}");
        }
    }
}
