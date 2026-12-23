use super::{GRACE, Screen, lock};
use std::io::Write;
use std::time::Duration;
use ui::keys::Key;
use ui::terminal::{Lent, Watched};

const CONSENT_ROWS: usize = 10;

impl<W: Write + Send + 'static> Screen<W> {
    pub fn lend(&self) -> Result<(usize, usize), String> {
        lock(&self.ui).lend()
    }

    pub fn lent_size(&self) -> (usize, usize) {
        lock(&self.ui).lent_size()
    }

    pub fn lent_write(&self, codes: &str) -> Result<(), String> {
        lock(&self.ui).lent_write(codes)
    }

    pub fn lent_input(&self, wait: Duration) -> Lent {
        lock(&self.ui).lent_input(wait)
    }

    pub fn lent_key(&self, wait: Duration) -> Option<Key> {
        lock(&self.ui).lent_key(wait)
    }

    pub fn lent_room(&self) -> (usize, usize) {
        lock(&self.ui).lent_room()
    }

    pub fn lent_draw(
        &self,
        frame: &[String],
        cursor: Option<(usize, usize)>,
    ) -> Result<(), String> {
        lock(&self.ui).lent_draw(frame, cursor)
    }

    pub fn lent_theme(&self) -> ui::theme::Theme {
        *lock(&self.ui).theme()
    }

    pub fn farewell(&self, text: String) {
        lock(&self.ui).farewell(text);
    }

    pub fn take_back(&self) -> Result<(), String> {
        lock(&self.ui).take_back()
    }

    pub fn consented(
        &self,
        title: &str,
        body: &[String],
        choices: &[String],
        changed: &mut dyn FnMut() -> bool,
    ) -> Result<Option<usize>, String> {
        let body: Vec<&str> = body.iter().map(String::as_str).collect();
        let choices: Vec<&str> = choices.iter().map(String::as_str).collect();
        let shown = (0..body.len(), CONSENT_ROWS);
        let picked = lock(&self.ui).approve(title, &body, shown, (&choices, GRACE), changed)?;
        Ok(match picked {
            Watched::Picked(at) => Some(at),
            _ => None,
        })
    }
}
