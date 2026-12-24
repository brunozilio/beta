use super::Lender;
use crate::machine::Programs;
use crate::owners::Owner;
use crate::people::Person;
use crate::testing::{Scratch, parsed};
use access::Role;
use json::Value;
use std::path::Path;

fn owner(role: Role) -> Owner {
    Owner::from(&Person {
        id: "ana".to_string(),
        name: "Ana".to_string(),
        role,
        alone: false,
    })
}

type Lent = (Option<String>, Option<Vec<(String, String)>>);

fn lent(home: &Path, role: Role) -> Result<Lent, String> {
    let given = vec![("GH_TOKEN".to_string(), "server".to_string())];
    let lender = Lender {
        programs: &Programs::new(given),
        home,
        data: &home.join("board"),
    };
    let owner = owner(role);
    Ok((lender.accounts(&owner)?, lender.github(&owner)?))
}

#[test]
fn a_task_runs_with_the_accounts_of_whoever_owns_it() {
    let home = Scratch::new("lends");
    home.write("config.json", r#"{"sandbox":"docker"}"#);
    let (accounts, github) = lent(&home.0, Role::Operator).unwrap();
    let told = parsed(&accounts.unwrap());
    assert_eq!(told.get("id").and_then(Value::as_str), Some("ana"));
    assert_eq!(told.get("tools"), Some(&Value::Bool(true)));
    assert_eq!(github, None);
    assert_eq!(lent(&home.0, Role::Owner), Ok((None, None)));
}

#[test]
fn a_task_never_gets_the_servers_github_when_nothing_is_shared() {
    let home = Scratch::new("unlent");
    home.write("board/permissions.json", r#"{"tools":true}"#);
    let (_, github) = lent(&home.0, Role::Operator).unwrap();
    let all = github.unwrap();
    let token = all.iter().rfind(|(name, _)| name == "GH_TOKEN");
    assert_eq!(token.map(|(_, value)| value.as_str()), Some(""));
    home.write("board/permissions.json", "{");
    assert!(lent(&home.0, Role::Operator).is_err());
}
