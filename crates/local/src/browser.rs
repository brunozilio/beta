use sdk::ports;
use std::process::{Command, Stdio};

const MOST: usize = 8192;

pub struct Browser;

pub fn checked(url: &str) -> Result<&str, String> {
    let web = url.starts_with("http://") || url.starts_with("https://");
    let clean = url.len() <= MOST && !url.chars().any(|c| c.is_control() || c.is_whitespace());
    if web && clean {
        Ok(url)
    } else {
        Err(
            "only a single-line http:// or https:// address can be opened; check the URL"
                .to_string(),
        )
    }
}

fn opener() -> &'static str {
    if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    }
}

fn launch(url: &str) -> Result<(), String> {
    let program = opener();
    let status = Command::new(program)
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|error| format!("could not start {program}: {error}; open the address by hand"))?;
    status
        .success()
        .then_some(())
        .ok_or_else(|| format!("{program} failed; open the address by hand"))
}

impl ports::Browser for Browser {
    fn open(&self, url: &str, _code: Option<&str>) -> Result<(), String> {
        launch(checked(url)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn web_addresses_are_accepted() {
        assert!(checked("https://example.com/a?b=c&d=e").is_ok());
        assert!(checked("http://127.0.0.1:8080/x").is_ok());
    }

    #[test]
    fn anything_else_is_refused() {
        for url in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "ftp://example.com",
            "-a /Applications/Calculator.app",
            "https://a.com/x y",
            "https://a.com/\nx",
            "",
        ] {
            assert!(checked(url).is_err(), "{url}");
        }
    }
}
