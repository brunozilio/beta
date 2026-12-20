use super::reached;
use access::{Principal, Role};
use builtin::store::Personal;
use remote::audit::By;

fn by(id: &str, role: Role) -> By {
    let who = Principal {
        id: id.to_string(),
        name: id.to_string(),
        role,
    };
    By { who, via: "phone" }
}

fn session(manages: bool) -> Personal {
    Personal {
        id: "ana".to_string(),
        manages,
        ..Personal::default()
    }
}

#[test]
fn only_whoever_opened_a_session_changes_its_accounts() {
    let ana = session(false);
    let at = |by: &By| reached(Some(&ana), by);
    assert_eq!(at(&by("ana", Role::Operator)), (true, false));
    assert_eq!(at(&by("bob", Role::Operator)), (true, true));
    assert_eq!(at(&by("eve", Role::Admin)), (true, true));
    assert_eq!(at(&By::itself("agent", "agent")), (true, false));
}

#[test]
fn an_operator_in_the_session_of_whoever_manages_the_server_does_not_manage_it() {
    let managing = session(true);
    assert_eq!(
        reached(Some(&managing), &by("ana", Role::Admin)),
        (false, false)
    );
    assert_eq!(
        reached(Some(&managing), &by("bob", Role::Operator)),
        (true, true)
    );
    assert_eq!(reached(None, &by("bob", Role::Operator)), (true, true));
    assert_eq!(reached(None, &by("eve", Role::Admin)), (false, false));
    assert_eq!(reached(None, &By::owner("terminal")), (false, false));
}
