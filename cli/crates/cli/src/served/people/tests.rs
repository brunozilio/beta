use super::Roll;
use access::{People, Role};

fn roll(name: &str) -> Roll {
    let home = std::env::temp_dir().join(format!("cli-roll-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    Roll { home }
}

#[test]
fn the_page_manages_the_same_people_the_terminal_adds() {
    let roll = roll("same");
    remote::people::add(&roll.home, "boss", Role::Admin).unwrap();
    let key = roll.invite("ana", Role::Viewer).unwrap();
    assert!(remote::files::is_key(&key));
    roll.assign("ana", Role::Operator).unwrap();
    roll.admit("ana", false).unwrap();
    let ana = roll
        .all()
        .into_iter()
        .find(|each| each.name == "ana")
        .unwrap();
    assert_eq!(
        (ana.role, ana.active, ana.password, ana.passkeys),
        (Role::Operator, false, true, 0)
    );
    let listed = remote::people::all(&roll.home);
    assert!(listed.iter().any(|each| each.name == "ana" && each.off));
}

#[test]
fn nobody_is_invited_as_owner_and_the_last_administrator_stays() {
    let roll = roll("refused");
    assert!(roll.invite("ana", Role::Owner).is_err());
    roll.invite("ana", Role::Admin).unwrap();
    assert!(roll.admit("ana", false).is_err());
    assert!(roll.assign("ana", Role::Viewer).is_err());
    assert!(roll.all()[0].active);
}
