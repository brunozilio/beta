use super::Inner;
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
