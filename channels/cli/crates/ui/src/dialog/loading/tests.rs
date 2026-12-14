use super::*;
use crate::keys::Key;
use crate::theme::Level;

#[test]
fn a_loading_panel_shows_its_title_and_what_it_waits_for_with_moving_dots() {
    let mut dialog = Dialog::loading("Main model", "Loading models");
    let text = dialog.lines(&Theme::new(Level::Plain), 40).join("\n");
    assert!(text.contains("Main model"), "{text}");
    assert!(text.contains("Loading models."), "{text}");
    assert!(!text.contains("No matches"), "{text}");
    assert_eq!(dialog.cursor(), None);
    dialog.since = Instant::now().checked_sub(std::time::Duration::from_millis(900));
    let text = dialog.lines(&Theme::new(Level::Plain), 40).join("\n");
    assert!(text.contains("Loading models..."), "{text}");
    assert_eq!(dialog.answer(&Key::Down), None);
}
