use builtin::project::Copied;
use std::env;
use std::io::Write;
use words::tr;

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
            toolbox::brand::folder()
        )
    );
}

#[cfg(test)]
mod tests;
