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
mod tests {
    use super::start;
    use std::io::{Read, Write};

    fn folder(script: &str) -> std::path::PathBuf {
        let folder = std::env::temp_dir().join(format!(
            "{}-plugin-{}-{}",
            sys::brand::name(),
            std::process::id(),
            script.len()
        ));
        std::fs::create_dir_all(&folder).unwrap();
        let program = folder.join("run");
        std::fs::write(&program, script).unwrap();
        let mut permissions = std::fs::metadata(&program).unwrap().permissions();
        std::os::unix::fs::PermissionsExt::set_mode(&mut permissions, 0o700);
        std::fs::set_permissions(&program, permissions).unwrap();
        folder
    }

    #[test]
    fn a_plugin_speaks_over_its_own_streams_with_no_inherited_environment() {
        let folder = folder("#!/bin/sh\nread line\necho \"$line ${HOME:-none}\"\necho oops >&2\n");
        let mut started = start(&folder, "run").unwrap();
        started.input.write_all(b"hello\n").unwrap();
        let mut answer = String::new();
        started.output.read_to_string(&mut answer).unwrap();
        assert_eq!(answer, "hello none\n");
        let log = std::fs::read_to_string(folder.join("plugin.log")).unwrap();
        assert_eq!(log, "oops\n");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_missing_program_says_to_install_the_plugin_again() {
        let refused = start(&std::env::temp_dir(), "no-such-plugin-program").err();
        assert!(refused.unwrap().contains("install the plugin again"));
    }
}
