use super::FakeHost;
use sdk::ports::{Arrival, Browser, Callback, Listening};
use std::sync::atomic::Ordering;

impl Browser for FakeHost {
    fn open(&self, url: &str, code: Option<&str>) -> Result<(), String> {
        self.opened
            .borrow_mut()
            .push((url.to_string(), code.map(str::to_string)));
        Ok(())
    }
}

impl Callback for FakeHost {
    fn listen(&self, port: u16, path: &str) -> Result<Listening, String> {
        let port = if port == 0 { 7 } else { port };
        self.listeners.borrow_mut().push((port, path.to_string()));
        Ok(Listening {
            listener: self.listeners.borrow().len() - 1,
            redirect: format!("http://localhost:{port}{path}"),
            port,
        })
    }

    fn next(&self, listener: usize, _state: &str, _others: &[&str]) -> Result<Arrival, String> {
        if self.listeners.borrow().get(listener).is_none() {
            return Err("no such callback listener".to_string());
        }
        let (path, query) = self
            .visits
            .borrow_mut()
            .pop_front()
            .ok_or("the sign-in timed out")?;
        self.answers
            .borrow_mut()
            .push(Some((path.clone(), query.clone())));
        Ok(Arrival {
            answer: self.answers.borrow().len() - 1,
            path,
            query,
        })
    }

    fn code(&self, answer: usize) -> Result<String, String> {
        let answers = self.answers.borrow();
        let (_, query) = answers
            .get(answer)
            .cloned()
            .flatten()
            .ok_or("the callback was already answered")?;
        crate::ai_providers::support::oauth::query_value(&query, "code")
            .ok_or_else(|| "the sign-in returned no code".to_string())
    }

    fn redirect(&self, answer: usize, to: &str) -> Result<(), String> {
        self.close(answer)?;
        self.answered.borrow_mut().push(format!("redirect {to}"));
        Ok(())
    }

    fn confirm(&self, answer: usize, text: &str) -> Result<bool, String> {
        if !matches!(self.answers.borrow().get(answer), Some(Some(_))) {
            return Err("the callback was already answered".to_string());
        }
        self.asked.borrow_mut().push(text.to_string());
        Ok(!self.declined.load(Ordering::SeqCst))
    }

    fn finish(&self, answer: usize, error: Option<&str>) -> Result<(), String> {
        self.close(answer)?;
        self.answered
            .borrow_mut()
            .push(error.map_or("done".to_string(), |text| format!("failed {text}")));
        Ok(())
    }

    fn cancel(&self, cancelled: bool) {
        self.stopped.store(cancelled, Ordering::SeqCst);
    }

    fn cancelled(&self) -> bool {
        self.stopped.load(Ordering::SeqCst)
    }
}

impl FakeHost {
    fn close(&self, answer: usize) -> Result<(), String> {
        let mut answers = self.answers.borrow_mut();
        match answers.get_mut(answer) {
            Some(slot @ Some(_)) => {
                *slot = None;
                Ok(())
            }
            _ => Err("the callback was already answered".to_string()),
        }
    }
}
