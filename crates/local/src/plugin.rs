use std::fs::File;
use std::io::{self, Read};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

const LOG: &str = "plugin.log";

pub struct Started {
    pub output: Box<dyn Read + Send>,
    pub input: ChildStdin,
}

struct Output {
    pipe: ChildStdout,
    child: Child,
}

impl Read for Output {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.pipe.read(buffer)
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub fn start(folder: &Path, command: &str) -> Result<Started, String> {
    let program = folder.join(command);
    if !program.is_file() {
        return Err(format!(
            "the plugin program {} is missing; install the plugin again",
            program.display()
        ));
    }
    let log = File::create(folder.join(LOG)).map_err(|error| {
        format!(
            "cannot write the log of the plugin in {}: {error}",
            folder.display()
        )
    })?;
    let mut child = Command::new(&program)
        .current_dir(folder)
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::from(log))
        .process_group(0)
        .spawn()
        .map_err(|error| format!("cannot start the plugin {}: {error}", program.display()))?;
    let (Some(input), Some(pipe)) = (child.stdin.take(), child.stdout.take()) else {
        let _ = child.kill();
        let _ = child.wait();
        return Err("the plugin's streams could not be opened; try again".to_string());
    };
    Ok(Started {
        output: Box::new(Output { pipe, child }),
        input,
    })
}

#[cfg(test)]
mod tests;
