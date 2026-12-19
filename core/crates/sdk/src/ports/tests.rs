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

#[test]
fn a_callback_that_takes_no_address_by_hand_says_so() {
    let refused = Plain.pasted("http://localhost:1/cb").unwrap_err();
    assert!(refused.contains("by hand"), "{refused}");
}

struct Texts;

impl Files for Texts {
    fn read(&self, _path: &str) -> Result<String, String> {
        Err("unused".to_string())
    }

    fn write(&self, _path: &str, _text: &str) -> Result<(), String> {
        Err("unused".to_string())
    }

    fn append(&self, _path: &str, _text: &str) -> Result<(), String> {
        Err("unused".to_string())
    }

    fn list(&self, _folder: &str) -> Result<Vec<Entry>, String> {
        Err("unused".to_string())
    }

    fn exists(&self, _path: &str) -> bool {
        true
    }

    fn remove(&self, _path: &str) -> Result<(), String> {
        Err("unused".to_string())
    }
}

#[test]
fn files_that_cannot_count_the_names_of_a_file_refuse_instead_of_answering_one() {
    let refused = Texts.links("/work/notes.md").unwrap_err();
    assert!(refused.contains("cannot say how many names"), "{refused}");
    assert!(refused.contains("/work/notes.md"), "{refused}");
}

struct Counter(std::sync::atomic::AtomicU64);

impl Random for Counter {
    fn token(&self, length: usize) -> String {
        let n = self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        format!("{n:0>length$}")
    }

    fn uuid(&self) -> String {
        String::new()
    }
}

#[test]
fn a_fraction_is_drawn_from_tokens_within_zero_and_one() {
    let random = Counter(std::sync::atomic::AtomicU64::new(0));
    let draws: Vec<f64> = (0..200).map(|_| random.fraction()).collect();
    assert!(draws.iter().all(|draw| (0.0..1.0).contains(draw)));
    assert!(draws.iter().any(|draw| *draw < 0.5) && draws.iter().any(|draw| *draw >= 0.5));
    let again = Counter(std::sync::atomic::AtomicU64::new(0));
    assert_eq!(again.fraction(), draws[0]);
}
