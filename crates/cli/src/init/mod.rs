use builtin::project::Copied;
use std::env;
use std::io::Write;
use sys::tr;

const INIT: &str = "init";

pub fn asked(args: &[String]) -> Result<bool, String> {
    match args {
        [only] if only == INIT => Ok(true),
        [first, ..] if first == INIT => Err(tr!(
            "{} init takes no arguments; run it in the folder of the repository",
            sys::brand::name()
        )),
        _ => Ok(false),
    }
}

pub fn run() -> Result<(), String> {
    let folder = env::current_dir().map_err(|problem| problem.to_string())?;
    let made = builtin::project::init::init(&local::files::Files, &folder.to_string_lossy())?;
    told(&made, &mut std::io::stdout());
    Ok(())
}

fn told(made: &Copied, out: &mut dyn Write) {
    let written = made.written.iter().map(|path| tr!("created {}", path));
    let kept = made.kept.iter().map(|path| tr!("kept {}", path));
    for line in written.chain(kept) {
        let _ = writeln!(out, "{line}");
    }
    let _ = writeln!(
        out,
        "{}",
        tr!(
            "commit the {} folder so the team shares its settings, skills and agents",
            sys::brand::folder()
        )
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_string).collect()
    }

    #[test]
    fn only_a_bare_init_is_asked() {
        assert_eq!(asked(&words("init")), Ok(true));
        assert_eq!(asked(&words("-p init")), Ok(false));
        assert_eq!(asked(&[]), Ok(false));
        assert!(
            asked(&words("init here"))
                .unwrap_err()
                .contains("no arguments")
        );
    }

    #[test]
    fn it_names_what_it_created_and_what_it_kept() {
        let made = Copied {
            written: vec!["a".into()],
            kept: vec!["b".into()],
            unknown: Vec::new(),
        };
        let mut out = Vec::new();
        told(&made, &mut out);
        let said = String::from_utf8(out).unwrap();
        assert!(said.starts_with("created a\nkept b\ncommit the "));
    }
}
