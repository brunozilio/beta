use super::Inner;
use json::Value;
use sdk::front::Request;
use sdk::{Front, Show};
use testkit::Screen;

#[test]
fn only_an_agent_thread_passes_on_its_text_and_is_stopped_by_its_id() {
    let screen = Screen::default();
    Inner::new(&screen, "title").show(&Show::Text("A title"));
    let thread = Inner::thread(&screen, "explore-1", "Look around");
    thread.show(&Show::Text("found it"));
    assert_eq!(screen.agents(), ["text:explore-1:found it"]);
    screen.stop("explore-1");
    assert!(thread.cancelled());
    assert!(!Inner::new(&screen, "Look around").cancelled());
}

fn asked(tool: &'static str, from: Option<&'static str>) -> Request<'static> {
    Request {
        tool,
        args: &Value::Null,
        preview: None,
        reason: None,
        from,
    }
}

#[test]
fn an_approval_a_thread_asks_for_names_the_thread_that_made_the_call() {
    let screen = Screen::default();
    let thread = Inner::thread(&screen, "explore-1", "Look around");
    thread.approve(&asked("note", None));
    thread.approve(&asked("look", Some("explore-2")));
    assert_eq!(
        screen.approvals(),
        ["note from explore-1", "look from explore-2"]
    );
}

#[derive(Default)]
struct Whole(std::sync::Mutex<Vec<String>>);

impl Front for Whole {
    fn show(&self, _event: &Show) {}

    fn approve(&self, _request: &Request) -> sdk::Answer {
        sdk::Answer::No
    }

    fn ask(&self, _questions: &[sdk::Question]) -> Option<Vec<Vec<String>>> {
        None
    }

    fn ask_from(&self, tool: &str, _questions: &[sdk::Question]) -> Option<Vec<Vec<String>>> {
        self.0.lock().unwrap().push(format!("{tool} asks"));
        None
    }

    fn cancelled(&self) -> bool {
        false
    }

    fn within(&self, id: &str, event: &Show) {
        let mut told = self.0.lock().unwrap();
        told.push(match event {
            Show::Call { id: call, name, .. } => format!("{id} {call} {name}"),
            Show::Thinking(piece) => format!("{id} thinks {piece}"),
            _ => format!("{id} other"),
        });
    }
}

#[test]
fn a_question_a_tool_of_a_thread_signs_reaches_the_person_signed() {
    let whole = Whole::default();
    let thread = Inner::thread(&whole, "explore-1", "Look around");
    assert_eq!(thread.ask_from("draw", &[]), None);
    assert_eq!(*whole.0.lock().unwrap(), ["draw asks"]);
}

#[test]
fn a_front_that_wants_the_whole_of_a_thread_gets_every_event_with_its_id() {
    let whole = Whole::default();
    let thread = Inner::thread(&whole, "explore-1", "Look around");
    thread.show(&Show::Thinking("hm"));
    thread.show(&Show::Call {
        id: "c1",
        name: "Read",
        args: &Value::Null,
        preview: None,
    });
    Inner::new(&whole, "title").show(&Show::Thinking("no"));
    let told = whole.0.lock().unwrap().clone();
    assert_eq!(told, ["explore-1 thinks hm", "explore-1 c1 Read"]);
}
