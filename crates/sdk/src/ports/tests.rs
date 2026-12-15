use super::*;

struct Plain;

impl Callback for Plain {
    fn listen(&self, _port: u16, _path: &str) -> Result<Listening, String> {
        Err("unused".to_string())
    }

    fn next(&self, _listener: usize, _state: &str, _others: &[&str]) -> Result<Arrival, String> {
        Err("unused".to_string())
    }

    fn code(&self, _answer: usize) -> Result<String, String> {
        Err("unused".to_string())
    }

    fn redirect(&self, _answer: usize, _to: &str) -> Result<(), String> {
        Err("unused".to_string())
    }

    fn finish(&self, _answer: usize, _error: Option<&str>) -> Result<(), String> {
        Err("unused".to_string())
    }
}

#[test]
fn a_callback_that_cannot_ask_the_person_refuses_to_confirm_instead_of_agreeing() {
    let refused = Plain.confirm(0, "Sign in to example?").unwrap_err();
    assert!(refused.contains("cannot ask you to confirm"), "{refused}");
}
