use super::houses::ran;
use std::collections::BTreeSet;
use std::sync::{Mutex, PoisonError};

const LOCAL: &str = "localhost/";

pub struct Stock {
    runtime: String,
    lacking: Mutex<BTreeSet<String>>,
}

impl Stock {
    pub fn of(runtime: &str) -> Stock {
        Stock {
            runtime: runtime.to_string(),
            lacking: Mutex::default(),
        }
    }

    fn has(&self, image: &str) -> bool {
        ran(&self.runtime, &["image", "inspect", image]).is_ok()
    }

    pub fn lacking(&self) -> String {
        let mut lacking = self.lacking.lock().unwrap_or_else(PoisonError::into_inner);
        lacking.retain(|image| !self.has(image));
        let all: Vec<&str> = lacking.iter().map(String::as_str).collect();
        all.join(", ")
    }

    pub fn takes(&self, image: &str) -> Result<(), String> {
        if self.has(image) {
            return Ok(());
        }
        let missing = match image.starts_with(LOCAL) {
            true => format!(
                "the image {image} was built on the server and is not on this machine; build it here too"
            ),
            false => match ran(&self.runtime, &["pull", "--quiet", image]) {
                Ok(_) => return Ok(()),
                Err(why) => format!("the image {image} cannot be downloaded: {why}"),
            },
        };
        let mut lacking = self.lacking.lock().unwrap_or_else(PoisonError::into_inner);
        lacking.insert(image.to_string());
        Err(missing)
    }
}

#[cfg(test)]
mod tests;
