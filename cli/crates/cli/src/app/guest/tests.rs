use super::refused;
use remote::audit::By;

fn by(id: &str, via: &'static str) -> By {
    let mut by = By::owner(via);
    by.who.id = id.to_string();
    by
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
