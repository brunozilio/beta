mod events;

use crate::bmp::bmp;
use crate::keys::{Chord, Modifier};
use crate::port::{App, Desktop, Display, Frame, Picture, Pointer, Target, Window};
use apple::quartz::{self, Listed};
use events::Held;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::AtomicBool;

const MENUS: i64 = 101;

pub struct Mac {
    home: PathBuf,
    held: Held,
}

fn frame(listed: &Listed) -> Frame {
    Frame {
        x: listed.bounds.origin.x as i32,
        y: listed.bounds.origin.y as i32,
        width: listed.bounds.width.max(0.0) as u32,
        height: listed.bounds.height.max(0.0) as u32,
    }
}

fn run(program: &str, arguments: &[&str]) -> Result<(), String> {
    let status = Command::new(program)
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|error| format!("cannot run {program}: {error}"))?;
    match status.success() {
        true => Ok(()),
        false => Err(format!("{program} failed")),
    }
}

impl Mac {
    pub fn open(home: PathBuf) -> Result<Mac, String> {
        if !quartz::may_control() {
            return Err("allow the terminal under System Settings, Privacy & Security, Accessibility, then try again".to_string());
        }
        if !quartz::may_capture() {
            return Err("allow the terminal under System Settings, Privacy & Security, Screen Recording, then reopen it".to_string());
        }
        Ok(Mac {
            home,
            held: Held::default(),
        })
    }

    fn installed(&self) -> Vec<App> {
        let folders = [
            PathBuf::from("/Applications"),
            PathBuf::from("/System/Applications"),
            self.home.join("Applications"),
        ];
        let entries = folders
            .iter()
            .filter_map(|folder| fs::read_dir(folder).ok());
        let paths = entries.flatten().flatten().map(|entry| entry.path());
        let apps = paths.filter(|path| path.extension().is_some_and(|each| each == "app"));
        let apps = apps.filter_map(|path| {
            let name = path.file_stem()?.to_string_lossy().into_owned();
            let id = quartz::bundle_at(path.to_str()?);
            (!id.is_empty()).then_some(App { id, name })
        });
        apps.collect()
    }
}

impl Desktop for Mac {
    fn displays(&mut self) -> Result<Vec<Display>, String> {
        let found = quartz::displays().into_iter().enumerate();
        let displays = found.map(|(at, bounds)| Display {
            name: format!("display {}", at + 1),
            frame: frame(&Listed {
                bounds,
                ..Listed::default()
            }),
        });
        Ok(displays.collect())
    }

    fn apps(&mut self) -> Result<Vec<App>, String> {
        let mut apps: Vec<App> = Vec::new();
        let installed = self.installed();
        for window in self.windows()? {
            if !apps.iter().any(|app| app.id == window.app) {
                let known = installed.iter().find(|app| app.id == window.app);
                let name = known.map_or_else(|| window.app.clone(), |app| app.name.clone());
                apps.push(App {
                    id: window.app,
                    name,
                });
            }
        }
        for each in installed {
            if !apps.iter().any(|app| app.id == each.id) {
                apps.push(each);
            }
        }
        Ok(apps)
    }

    fn windows(&mut self) -> Result<Vec<Window>, String> {
        let listed = quartz::windows();
        let owners: Vec<(i32, u32)> = listed
            .iter()
            .filter(|each| each.layer == 0)
            .map(|each| (each.pid, each.id))
            .collect();
        let windows = listed.into_iter().filter_map(|each| {
            let owner = match each.layer {
                0 => None,
                1..=MENUS => {
                    let found = owners.iter().find(|(pid, _)| *pid == each.pid)?;
                    Some(u64::from(found.1))
                }
                _ => return None,
            };
            let bundle = quartz::bundle_of(each.pid);
            let app = match bundle.is_empty() {
                true => each.owner.clone(),
                false => bundle,
            };
            (!app.is_empty()).then(|| Window {
                owner,
                id: u64::from(each.id),
                pid: each.pid.unsigned_abs(),
                app,
                frame: frame(&each),
                title: each.title,
            })
        });
        Ok(windows.collect())
    }

    fn capture(&mut self, window: &Window) -> Result<Picture, String> {
        let picture = self.native(window)?;
        let size = (window.frame.width.max(1), window.frame.height.max(1));
        Ok(match (picture.width, picture.height) == size {
            true => picture,
            false => crate::session::shrunk(&picture, size),
        })
    }

    fn native(&mut self, window: &Window) -> Result<Picture, String> {
        let file =
            std::env::temp_dir().join(format!("computer-{}-{}.bmp", std::process::id(), window.id));
        let path = file.to_string_lossy().into_owned();
        let id = window.id.to_string();
        run(
            "/usr/sbin/screencapture",
            &["-x", "-o", "-t", "bmp", "-l", &id, &path],
        )?;
        let bytes = fs::read(&file);
        let _ = fs::remove_file(&file);
        bmp(&bytes.map_err(|error| format!("cannot read the capture: {error}"))?)
    }

    fn pointer(
        &mut self,
        target: Target,
        at: (i32, i32),
        act: Pointer,
        held: &[Modifier],
    ) -> Result<(), String> {
        events::pointed(&mut self.held, target, at, (act, held))
    }

    fn key(&mut self, target: Target, chord: &Chord, down: bool) -> Result<(), String> {
        events::keyed(target, chord, down)
    }

    fn text(&mut self, target: Target, text: &str, cancel: &AtomicBool) -> Result<(), String> {
        events::typed(target, text, cancel)
    }

    fn launch(&mut self, app: &App) -> Result<(), String> {
        run("/usr/bin/open", &["-g", "-b", &app.id])
    }

    fn clipboard(&mut self) -> Result<String, String> {
        let output = Command::new("/usr/bin/pbpaste")
            .env("LC_CTYPE", "UTF-8")
            .output()
            .map_err(|error| format!("cannot read the clipboard: {error}"))?;
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }

    fn set_clipboard(&mut self, text: &str) -> Result<(), String> {
        let failed = |error: std::io::Error| format!("cannot write the clipboard: {error}");
        let mut child = Command::new("/usr/bin/pbcopy")
            .env("LC_CTYPE", "UTF-8")
            .stdin(Stdio::piped())
            .spawn()
            .map_err(failed)?;
        if let Some(mut input) = child.stdin.take() {
            input.write_all(text.as_bytes()).map_err(failed)?;
        }
        child.wait().map(|_| ()).map_err(failed)
    }
}
