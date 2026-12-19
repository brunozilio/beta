use super::Boarding;
use remote::Page;
use remote::daemon::Pages;
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Seen {
    said: Mutex<Vec<String>>,
    before: Vec<String>,
}

impl Pages for Seen {
    fn open(&self, page: &Page) -> Result<String, String> {
        self.said.lock().unwrap().push(page.workspace.to_string());
        Ok("http://127.0.0.1:4747".to_string())
    }

    fn close(&self, _: &str) -> Result<bool, String> {
        self.said.lock().unwrap().push("closed".to_string());
        Ok(true)
    }

    fn close_all(&self) {}

    fn running(&self) -> Vec<String> {
        self.before.clone()
    }
}

fn boarding(before: &[&str]) -> (Arc<Seen>, Arc<Boarding>) {
    let seen = Arc::new(Seen {
        before: before.iter().map(|each| each.to_string()).collect(),
        ..Seen::default()
    });
    let home = std::env::temp_dir().join("cli-boarding");
    let boarding = Boarding::new(&home.to_string_lossy(), seen.clone());
    (seen, Arc::new(boarding))
}

#[test]
fn the_board_opens_with_the_server_and_closes_with_it() {
    let (seen, boarding) = boarding(&[]);
    assert_eq!(boarding.open("/srv/a"), Some(4747));
    assert_eq!(boarding.known(), Some(4747));
    boarding.close();
    assert_eq!(boarding.known(), None);
    assert_eq!(*seen.said.lock().unwrap(), ["/srv/a", "closed"]);
}

#[test]
fn a_page_someone_had_open_before_stays_open() {
    let (seen, boarding) = boarding(&["http://127.0.0.1:4747"]);
    boarding.open("/srv/a");
    boarding.close();
    assert_eq!(*seen.said.lock().unwrap(), ["/srv/a"]);
}
