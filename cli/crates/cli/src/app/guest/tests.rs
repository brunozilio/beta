use super::refused;
use remote::audit::By;

fn by(id: &str, via: &'static str) -> By {
    let mut by = By::owner(via);
    by.who.id = id.to_string();
    by
}

#[test]
fn a_visitor_passes_only_toward_a_browser_of_their_own() {
    let visitor = By::owner("web");
    let none: super::Flag = std::sync::Arc::new(|| false);
    let own: super::Flag = std::sync::Arc::new(|| true);
    assert!(super::blocked("someone-else", &visitor, &none).is_some());
    assert!(super::blocked("someone-else", &visitor, &own).is_none());
}

#[test]
fn nothing_that_starts_by_itself_drives_the_computer() {
    assert!(super::alone(&By::itself("agent", "agent"), false).is_some());
    assert!(super::alone(&By::owner("web"), false).is_none());
    let trail = crate::trail::Trail::new("/nonexistent", "w", By::owner("web"));
    trail.woken(true);
    assert!(super::alone(&trail.by(), trail.is_woken()).is_some());
    assert_eq!(trail.by().via, "web");
}

#[test]
fn only_the_person_whose_browser_it_is_has_the_agent_use_it() {
    assert_eq!(refused("ana", &by("ana", "web")), None);
    assert!(refused("ana", &by("bia", "web")).is_some());
    assert!(refused("ana", &by("owner", "web")).is_some());
    assert!(refused("owner", &by("bia", "terminal")).is_some());
    assert_eq!(refused("owner", &By::owner("terminal")), None);
    assert_eq!(refused("owner", &By::itself("agent", "agent")), None);
}
