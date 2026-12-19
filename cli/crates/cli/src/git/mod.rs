mod args;
mod clone;
mod picker;

pub use args::{Wanted, asked};

use clone::Ports;
use std::env;
use std::io::Write;
use ui::terminal::Terminal;
use words::tr;

pub fn run(wanted: &Wanted) -> Result<(), String> {
    let folder = env::current_dir().map_err(|problem| problem.to_string())?;
    let folder = folder.to_string_lossy().to_string();
    let shell = local::shell::Shell::new(env::vars().collect());
    let ports = Ports {
        shell: &shell,
        files: &local::files::Files,
        folder: &folder,
    };
    let mut term = Terminal::open(Vec::new());
    let theme = *term.theme();
    if term.interactive() {
        term.print(&crate::screen::header(
            &theme,
            std::slice::from_ref(&folder),
        ))?;
    }
    let names = clone::chosen(&ports, wanted)?;
    let picked = picker::picked(&mut term, wanted, names)?;
    drop(term);
    let mut out = std::io::stdout();
    match picked {
        Some(names) => clone::clone_all(&ports, &wanted.owner, &names, (&theme, &mut out)),
        None => {
            let _ = writeln!(out, "{}", theme.dim(tr!("Nothing was cloned.")));
            Ok(())
        }
    }
}
