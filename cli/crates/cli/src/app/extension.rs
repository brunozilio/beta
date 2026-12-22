use browser::setup;
use commands::{Catch, Chromium, Extension, Overview};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;
use words::tr;

const STOP_POLL: Duration = Duration::from_millis(100);

pub struct Hub;

fn found(chromium: &Chromium) -> Result<setup::Chromium, String> {
    let installed = setup::installed().into_iter();
    let mut same = installed.filter(|each| each.name == chromium.name);
    same.next().ok_or_else(|| {
        tr!(
            "{} is no longer installed; open chrome://extensions in it yourself",
            chromium.name
        )
    })
}

impl Extension for Hub {
    fn connected(&self) -> Result<Vec<String>, String> {
        browser::connected()
    }

    fn guided(&self) -> Option<String> {
        let person = super::machine::personal();
        if person.as_ref().is_some_and(|person| !person.tools) {
            let off = tr!("Using your own browser is off on this server. Ask an administrator.");
            return Some(off.to_string());
        }
        let (page, published) = crate::served::page(&super::startup::home().ok()?);
        let here = browser::connected().is_ok_and(|connected| !connected.is_empty());
        (person.is_some() || published && !here).then(|| {
            tr!(
                "Open {} in the browser the agent should use, then Settings, My account, Browser.",
                page
            )
        })
    }

    fn status(&self) -> Result<String, String> {
        let status = browser::status()?;
        let lines: Vec<String> = status.lines().map(words::translate).collect();
        Ok(lines.join("\n"))
    }

    fn overview(&self) -> Result<Overview, String> {
        let overview = browser::overview()?;
        Ok(Overview {
            role: words::translate(&overview.role),
            folder: overview.folder.to_string_lossy().into_owned(),
            browsers: overview
                .browsers
                .into_iter()
                .map(|each| each.name)
                .collect(),
            paused: overview.paused,
        })
    }

    fn offered(&self) -> bool {
        browser::offered()
    }

    fn disconnect(&self) -> Result<(), String> {
        browser::disconnect()
    }

    fn reconnect(&self) -> Result<(), String> {
        browser::reconnect()
    }

    fn folder(&self) -> Result<String, String> {
        Ok(browser::folder()?.to_string_lossy().into_owned())
    }

    fn installed(&self) -> Vec<Chromium> {
        let installed = setup::installed().into_iter();
        let plain = |each: setup::Chromium| Chromium {
            name: each.name.to_string(),
            default: each.default,
        };
        installed.map(plain).collect()
    }

    fn open(&self, chromium: &Chromium) -> Result<(), String> {
        setup::open_extensions(&found(chromium)?)
    }

    fn copy(&self, text: &str) -> bool {
        setup::copy(text)
    }

    fn capture(
        &self,
        asked: &Catch,
        stopped: &(dyn Fn() -> bool + Sync),
    ) -> Result<String, String> {
        let (cancel, done) = (AtomicBool::new(false), AtomicBool::new(false));
        let wanted = browser::Capture {
            url: &asked.url,
            pattern: &asked.pattern,
            renames: &asked.renames,
            seconds: asked.seconds,
        };
        thread::scope(|scope| {
            scope.spawn(|| {
                while !done.load(Ordering::SeqCst) {
                    cancel.fetch_or(stopped(), Ordering::SeqCst);
                    thread::sleep(STOP_POLL);
                }
            });
            let caught = browser::capture(&wanted, &cancel);
            done.store(true, Ordering::SeqCst);
            caught
        })
    }
}
