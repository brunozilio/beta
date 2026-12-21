const SOON: usize = 160;

#[derive(Debug, Default)]
pub struct Thought {
    held: String,
    open: bool,
}

impl Thought {
    pub fn push(&mut self, piece: &str) -> Option<String> {
        self.held.push_str(piece);
        let due = !self.open || self.held.len() >= SOON || piece.contains('\n');
        if !due || self.held.is_empty() {
            return None;
        }
        self.open = true;
        Some(std::mem::take(&mut self.held))
    }

    pub fn close(&mut self) -> Option<String> {
        if !self.open {
            return None;
        }
        self.open = false;
        Some(std::mem::take(&mut self.held))
    }
}

#[cfg(test)]
mod tests;
