use super::Model;

pub struct Mark {
    tokens: Vec<u32>,
    states: Vec<Vec<u8>>,
    history: Vec<u8>,
}

impl Mark {
    pub fn tokens(&self) -> &[u32] {
        &self.tokens
    }
}

impl Model {
    pub fn mark(&mut self) -> Result<Mark, String> {
        self.flush()?;
        Ok(Mark {
            tokens: self.tokens.clone(),
            states: self.states.iter_mut().map(|state| state.save()).collect(),
            history: self.history.bytes().to_vec(),
        })
    }

    pub fn rewind(&mut self, mark: &Mark) {
        self.tokens.clone_from(&mark.tokens);
        self.uncommitted = None;
        self.unfolded = None;
        self.deferred = None;
        for (state, saved) in self.states.iter_mut().zip(&mark.states) {
            state.load(saved);
        }
        let history = self.history.bytes();
        if history.len() == mark.history.len() {
            history.copy_from_slice(&mark.history);
        }
    }
}
