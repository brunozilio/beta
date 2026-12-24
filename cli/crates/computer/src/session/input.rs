use super::view::scale;
use super::{Desk, paused, said, seconds};
use crate::keys::{Chord, Modifier, chord, modifiers};
use crate::port::{Pointer, Target, Window, halted};
use json::Value;
use sdk::Output;
use std::sync::atomic::AtomicBool;

const LEFT: u8 = 1;
const MIDDLE: u8 = 2;
const RIGHT: u8 = 3;
const MOST_REPEATS: u64 = 100;
const MOST_SCROLL: i32 = 100;

fn text_of(input: &Value) -> Result<&str, String> {
    let text = input.get("text").and_then(Value::as_str);
    text.ok_or_else(|| "text is missing".to_string())
}

impl Desk {
    fn point(&mut self, input: &Value, name: &str) -> Result<Option<(i32, i32)>, String> {
        let Some(given) = input.get(name) else {
            return Ok(None);
        };
        let pair: Vec<f64> = given
            .as_array()
            .unwrap_or_default()
            .iter()
            .filter_map(Value::as_f64)
            .collect();
        let [x, y] = pair[..] else {
            return Err(format!("{name} must be [x, y]"));
        };
        let frame = self.screen()?.frame;
        let by = scale(frame.width, frame.height);
        let at = |value: f64, from: i32| from.saturating_add((value / by) as i32);
        let point = (at(x, frame.x), at(y, frame.y));
        match frame.holds(point) {
            true => Ok(Some(point)),
            false => Err(format!("{name} is outside the screenshot")),
        }
    }

    fn under(&mut self, at: (i32, i32)) -> Result<Window, String> {
        let pressed = self.pressed.as_ref().map(|window| window.id);
        let windows = self.visible()?;
        let found = windows
            .iter()
            .find(|window| Some(window.id) == pressed)
            .or_else(|| windows.iter().find(|window| window.frame.holds(at)));
        found.cloned().ok_or_else(|| {
            "no approved application is at that point; take a screenshot".to_string()
        })
    }

    fn keyed(&mut self) -> Result<Window, String> {
        let windows = self.visible()?;
        if self.opening.is_some() {
            return Err(
                "the application just opened has no window yet; take a screenshot shortly".into(),
            );
        }
        let focus = self.focus;
        let found = windows.iter().find(|window| Some(window.id) == focus);
        let first = || windows.iter().find(|window| window.owner.is_none());
        found.or_else(first).cloned().ok_or_else(|| {
            "no approved application has a window; open one with open_application".to_string()
        })
    }

    fn foreground(&self, window: &Window) -> bool {
        self.grant(&window.app)
            .is_some_and(|grant| grant.foreground)
    }

    fn send(&mut self, window: &Window, act: Pointer, held: &[Modifier]) -> Result<(), String> {
        let foreground = self.foreground(window);
        let target = Target { window, foreground };
        self.desktop.pointer(target, self.cursor, act, held)
    }

    fn click(
        &mut self,
        window: &Window,
        (button, times): (u8, u8),
        held: &[Modifier],
    ) -> Result<(), String> {
        for _ in 0..times {
            self.send(window, Pointer::Press(button), held)?;
            self.send(window, Pointer::Release(button), held)?;
        }
        Ok(())
    }

    pub(super) fn pointed(&mut self, name: &str, input: &Value) -> Result<Output, String> {
        if name == "cursor_position" {
            let frame = self.screen()?.frame;
            let by = scale(frame.width, frame.height);
            let back = |at: i32, from: i32| (f64::from(at - from) * by) as i32;
            let (x, y) = (back(self.cursor.0, frame.x), back(self.cursor.1, frame.y));
            return said(format!("[{x}, {y}]"));
        }
        let held = match input.get("text").and_then(Value::as_str) {
            Some(text) => modifiers(text)?,
            None => Vec::new(),
        };
        let start = self.point(input, "start_coordinate")?;
        let end = self.point(input, "coordinate")?;
        if let Some(at) = start.or(end) {
            self.cursor = at;
        }
        if name == "left_mouse_up" && self.pressed.is_some() {
            self.released(&held)?;
            return said("released");
        }
        let window = self.under(self.cursor)?;
        self.send(&window, Pointer::Move, &held)?;
        match name {
            "left_click" => self.click(&window, (LEFT, 1), &held)?,
            "double_click" => self.click(&window, (LEFT, 2), &held)?,
            "triple_click" => self.click(&window, (LEFT, 3), &held)?,
            "right_click" => self.click(&window, (RIGHT, 1), &held)?,
            "middle_click" => self.click(&window, (MIDDLE, 1), &held)?,
            "left_mouse_down" => {
                self.send(&window, Pointer::Press(LEFT), &held)?;
                self.pressed = Some(window.clone());
            }
            "left_mouse_up" => self.send(&window, Pointer::Release(LEFT), &held)?,
            "left_click_drag" => {
                let end = end.ok_or("coordinate is missing")?;
                self.send(&window, Pointer::Press(LEFT), &held)?;
                self.cursor = end;
                let moved = self.send(&window, Pointer::Move, &held);
                self.send(&window, Pointer::Release(LEFT), &held)?;
                moved?;
            }
            "scroll" => self.scroll(&window, input, &held)?,
            "mouse_move" => return said("moved"),
            _ => return Err(format!("{name} is not a computer tool")),
        }
        self.raise(window.id);
        self.focus = Some(window.id);
        self.opening = None;
        let how = match self.foreground(&window) {
            true => "done",
            false => {
                "sent in the background; take a screenshot to confirm, since some applications ignore background input"
            }
        };
        said(how)
    }

    fn released(&mut self, held: &[Modifier]) -> Result<(), String> {
        let Some(window) = self.pressed.clone() else {
            return Ok(());
        };
        let _ = self.send(&window, Pointer::Move, held);
        self.send(&window, Pointer::Release(LEFT), held)?;
        self.pressed = None;
        Ok(())
    }

    pub fn let_go(&mut self) {
        let _ = self.released(&[]);
    }

    fn scroll(&mut self, window: &Window, input: &Value, held: &[Modifier]) -> Result<(), String> {
        let amount = input.get("scroll_amount").and_then(Value::as_f64);
        let amount = amount.ok_or("scroll_amount is missing")? as i32;
        let amount = amount.clamp(0, MOST_SCROLL);
        let (x, y) = match input.get("scroll_direction").and_then(Value::as_str) {
            Some("up") => (0, -amount),
            Some("down") => (0, amount),
            Some("left") => (-amount, 0),
            Some("right") => (amount, 0),
            _ => return Err("scroll_direction must be up, down, left or right".to_string()),
        };
        self.send(window, Pointer::Scroll(x, y), held)
    }

    fn allowed(&mut self, input: &Value) -> Result<(Chord, Window), String> {
        let chord = chord(text_of(input)?)?;
        let window = self.keyed()?;
        let system = self.grant(&window.app).is_some_and(|g| g.system_keys);
        if chord.system() && !system {
            return Err("system key combinations are not approved; request systemKeyCombos".into());
        }
        Ok((chord, window))
    }

    fn stroke(&mut self, window: &Window, chord: &Chord, down: bool) -> Result<(), String> {
        let foreground = self.foreground(window);
        self.desktop.key(Target { window, foreground }, chord, down)
    }

    pub(super) fn pressed_key(
        &mut self,
        input: &Value,
        cancel: &AtomicBool,
    ) -> Result<Output, String> {
        let (chord, window) = self.allowed(input)?;
        let repeat = input.get("repeat").and_then(Value::as_f64).unwrap_or(1.0);
        for _ in 0..(repeat as u64).clamp(1, MOST_REPEATS) {
            halted(cancel)?;
            self.stroke(&window, &chord, true)?;
            self.stroke(&window, &chord, false)?;
        }
        said("pressed")
    }

    pub(super) fn held_key(
        &mut self,
        input: &Value,
        cancel: &AtomicBool,
    ) -> Result<Output, String> {
        let time = seconds(input)?;
        let (chord, window) = self.allowed(input)?;
        self.stroke(&window, &chord, true)?;
        let waited = paused(time, cancel);
        self.stroke(&window, &chord, false)?;
        waited?;
        said("held")
    }

    pub(super) fn typed(&mut self, input: &Value, cancel: &AtomicBool) -> Result<Output, String> {
        let text = text_of(input)?;
        let window = self.keyed()?;
        let foreground = self.foreground(&window);
        let target = Target {
            window: &window,
            foreground,
        };
        self.desktop.text(target, text, cancel)?;
        said("typed")
    }
}
