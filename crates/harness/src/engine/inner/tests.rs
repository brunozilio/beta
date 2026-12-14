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
        warning: None,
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
