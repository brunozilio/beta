use std::path::Path;
use std::process::Command;

const SAID: usize = 20;

pub fn ran(program: &str, args: &[&str], folder: &Path) -> Result<String, String> {
    let output = Command::new(program)
        .args(args)
        .current_dir(folder)
        .output()
        .map_err(|error| format!("cannot run {program}: {error}; install it and try again"))?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    let said = String::from_utf8_lossy(&output.stderr);
    let lines: Vec<&str> = said.lines().collect();
    let last = lines[lines.len().saturating_sub(SAID)..].join("\n");
    Err(format!(
        "{program} {} failed in {}: {last}",
        args.first().unwrap_or(&""),
        folder.display()
    ))
}
