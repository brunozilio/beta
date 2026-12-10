use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

use crate::extension::{self, PORT};
use crate::host::{self, Link};

pub fn folder() -> Result<PathBuf, String> {
    Ok(extension::install_now()?.folder)
}

pub fn connected() -> Result<Vec<String>, String> {
    let browsers = host::link()?.browsers(&AtomicBool::new(false))?;
    Ok(browsers.into_iter().map(|each| each.name).collect())
}

pub fn status() -> Result<String, String> {
    let first = !extension::enabled();
    let folder = extension::install_now()?.folder;
    let link = host::link()?;
    let cancel = AtomicBool::new(false);
    let browsers = link.browsers(&cancel)?;
    let role = match link {
        Link::Local(_) => format!("This session hosts the browser link on 127.0.0.1:{PORT}."),
        Link::Remote { .. } => format!(
            "Another {} session hosts the browser link on 127.0.0.1:{PORT}.",
            sys::brand::title()
        ),
    };
    let mut lines = vec![role, format!("Extension: {}", folder.display())];
    match browsers.as_slice() {
        [] => lines.push(format!(
            "No browser is connected. In Chrome open chrome://extensions, turn on Developer mode, click Load unpacked and pick {}. Reload it there after updating {}.",
            folder.display(),
            sys::brand::title()
        )),
        _ => {
            lines.push("Connected browsers:".to_string());
            lines.extend(browsers.iter().map(|browser| {
                format!("  {} ({}, {})", browser.name, browser.platform, browser.device_id)
            }));
        }
    }
    if first {
        lines.push(format!(
            "The browser tools reach the agent from the next {} session.",
            sys::brand::title()
        ));
    }
    Ok(lines.join("\n"))
}
