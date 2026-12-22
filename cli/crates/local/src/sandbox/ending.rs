use super::END;
use std::process::{Command, Stdio};

pub struct Beyond {
    pub(super) runtime: String,
    pub(super) container: String,
    pub(super) run: String,
}

impl Beyond {
    pub(crate) fn end(&self) {
        let _ = Command::new(&self.runtime)
            .args(["exec", &self.container, "sh", "-c", END, &self.run])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

pub struct Single {
    pub(super) runtime: String,
    pub(super) name: String,
}

impl Single {
    pub fn end(&self) {
        let _ = Command::new(&self.runtime)
            .args(["rm", "-f", &self.name])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}
