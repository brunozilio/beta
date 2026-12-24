use super::{Consent, Decision, Desk, Wanted};
use crate::keys::{Chord, Modifier};
use crate::port::{App, Desktop, Display, Frame, Picture, Pointer, Target, Window};
use json::Value;
use sdk::Output;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

pub type Log = Arc<Mutex<Vec<String>>>;

pub struct Fake(pub Log);

fn app(id: &str, name: &str) -> App {
    App {
        id: id.to_string(),
        name: name.to_string(),
    }
}

fn window(id: u64, app: &str, (x, y): (i32, i32)) -> Window {
    Window {
        owner: None,
        id,
        pid: id as u32,
        app: app.to_string(),
        title: app.to_string(),
        frame: Frame {
            x,
            y,
            width: 100,
            height: 100,
        },
    }
}

impl Fake {
    fn note(&self, line: String) -> Result<(), String> {
        self.0.lock().unwrap().push(line);
        Ok(())
    }
}

impl Desktop for Fake {
    fn displays(&mut self) -> Result<Vec<Display>, String> {
        Ok(vec![Display {
            name: "main".to_string(),
            frame: Frame {
                x: 0,
                y: 0,
                width: 400,
                height: 300,
            },
        }])
    }

    fn apps(&mut self) -> Result<Vec<App>, String> {
        Ok(vec![
            app("edit", "Editor"),
            app("bank", "Bank"),
            app("calc", "Calculator"),
        ])
    }

    fn windows(&mut self) -> Result<Vec<Window>, String> {
        let mut open = vec![
            window(1, "bank", (0, 0)),
            window(2, "edit", (0, 0)),
            window(3, "calc", (50, 50)),
        ];
        let lines = self.0.lock().unwrap();
        if lines.iter().any(|line| line.starts_with("Press(3)")) {
            let mut menu = window(4, "edit", (20, 20));
            menu.owner = Some(2);
            open.push(menu);
        }
        if lines.iter().any(|line| line == "shown") {
            open.push(window(5, "Bank", (0, 0)));
        }
        Ok(open)
    }

    fn capture(&mut self, window: &Window) -> Result<Picture, String> {
        self.note(format!("capture {}", window.id))?;
        Ok(Picture {
            width: 100,
            height: 100,
            rgb: vec![window.id as u8 * 60; 30_000],
        })
    }

    fn native(&mut self, window: &Window) -> Result<Picture, String> {
        let mut picture = self.capture(window)?;
        if self.0.lock().unwrap().iter().any(|line| line == "retina") {
            picture.width = window.frame.width * 2;
            picture.height = window.frame.height * 2;
            let bytes = picture.width as usize * picture.height as usize * 3;
            picture.rgb = vec![picture.rgb[0]; bytes];
        }
        Ok(picture)
    }

    fn pointer(
        &mut self,
        target: Target,
        (x, y): (i32, i32),
        act: Pointer,
        held: &[Modifier],
    ) -> Result<(), String> {
        let (id, real) = (target.window.id, target.foreground);
        let stolen = self.0.lock().unwrap().iter().any(|line| line == "stolen");
        if stolen && matches!(act, Pointer::Move) {
            return Err("the window left the front".to_string());
        }
        self.note(format!("{act:?} {id} {x},{y} {real} {held:?}"))
    }

    fn key(&mut self, target: Target, chord: &Chord, down: bool) -> Result<(), String> {
        self.note(format!("key {} {} {down}", target.window.id, chord.key))
    }

    fn text(&mut self, target: Target, text: &str, _: &AtomicBool) -> Result<(), String> {
        self.note(format!("text {} {text}", target.window.id))
    }

    fn launch(&mut self, app: &App) -> Result<(), String> {
        self.note(format!("launch {}", app.id))
    }

    fn clipboard(&mut self) -> Result<String, String> {
        Ok("held".to_string())
    }

    fn set_clipboard(&mut self, text: &str) -> Result<(), String> {
        self.note(format!("clipboard {text}"))
    }
}

pub struct Says(pub Decision);

impl Consent for Says {
    fn ask(&self, _: &Wanted) -> Decision {
        self.0
    }
}

pub fn desk() -> (Desk, Log) {
    let log = Log::default();
    (Desk::new(Box::new(Fake(Arc::clone(&log)))), log)
}

pub fn call(desk: &mut Desk, name: &str, input: &str) -> Result<Output, String> {
    let input: Value = json::parse(input).unwrap();
    let allow = Says(Decision::Background);
    desk.call(name, &input, &allow, &AtomicBool::new(false))
}

pub fn taken(log: &Log) -> Vec<String> {
    std::mem::take(&mut *log.lock().unwrap())
}
