use super::END;
use super::places::unique;
use std::process::{Command, Stdio};

pub struct Beyond {
    pub(super) runtime: String,
    pub(super) container: String,
    pub(super) run: String,
}

impl Beyond {
    pub fn end(&self) {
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
    pub(crate) fn fresh(runtime: &str) -> Result<Single, String> {
        Ok(Single {
            runtime: runtime.to_string(),
            name: format!("{}-{}", sys::brand::name(), unique()?),
        })
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub fn end(&self) {
        let _ = Command::new(&self.runtime)
            .args(["rm", "-f", &self.name])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}
