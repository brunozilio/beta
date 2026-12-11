mod args;
mod clone;

pub use args::{Wanted, asked};

use clone::Ports;
use std::env;

pub fn run(wanted: &Wanted) -> Result<(), String> {
    let folder = env::current_dir().map_err(|problem| problem.to_string())?;
    let shell = local::shell::Shell::new(env::vars().collect());
    let ports = Ports {
        shell: &shell,
        files: &local::files::Files,
        folder: &folder.to_string_lossy(),
    };
    clone::clone(&ports, wanted, &mut std::io::stdout())
}
