use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

use crate::extension::{self, PORT};
use crate::host::{self, Link};

pub use crate::hub::BrowserInfo;

pub struct Overview {
    pub role: String,
    pub folder: PathBuf,
    pub browsers: Vec<BrowserInfo>,
    pub paused: bool,
}

pub fn folder() -> Result<PathBuf, String> {
    Ok(extension::install_now()?.folder)
}

pub fn connected() -> Result<Vec<String>, String> {
    let browsers = host::link()?.browsers(&AtomicBool::new(false))?;
    Ok(browsers.into_iter().map(|each| each.name).collect())
}

pub fn overview() -> Result<Overview, String> {
    let folder = extension::install_now()?.folder;
    let link = host::link()?;
    let browsers = link.browsers(&AtomicBool::new(false))?;
    let role = match link {
        Link::Local(_) => format!("this session, on 127.0.0.1:{PORT}"),
        Link::Remote { .. } => format!(
            "another {} session, on 127.0.0.1:{PORT}",
            toolbox::brand::title()
        ),
    };
    Ok(Overview {
        role,
        folder,
        browsers,
        paused: extension::paused(),
    })
}

pub fn disconnect() -> Result<(), String> {
    extension::pause(true)?;
    host::link()?.drop_all(&AtomicBool::new(false))
}

pub fn reconnect() -> Result<(), String> {
    extension::pause(false)?;
    host::link()?.drop_all(&AtomicBool::new(false))
}

pub fn status() -> Result<String, String> {
    let first = !extension::enabled();
    let overview = overview()?;
    let folder = overview.folder.display();
    let mut lines = vec![
        format!("Browser link: {}.", overview.role),
        format!("Extension: {folder}"),
    ];
    match overview.browsers.as_slice() {
        _ if overview.paused => lines.push(crate::hub::paused()),
        [] => lines.push(format!(
            "No browser is connected. In Chrome open chrome://extensions, turn on Developer mode, click Load unpacked and pick {folder}."
        )),
        browsers => {
            lines.push("Connected browsers:".to_string());
            lines.extend(browsers.iter().map(described));
        }
    }
    if first {
        lines.push(format!(
            "The browser tools reach the agent from the next {} session.",
            toolbox::brand::title()
        ));
    }
    Ok(lines.join("\n"))
}

pub fn described(browser: &BrowserInfo) -> String {
    format!(
        "  {} ({}, {})",
        browser.name, browser.platform, browser.device_id
    )
}
