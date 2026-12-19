use super::{Asked, Directory, User, answer};
use json::Value;
use std::sync::Mutex;

#[derive(Default)]
struct Kept(Mutex<Vec<User>>);

impl Directory for Kept {
    fn all(&self) -> Vec<User> {
        self.0.lock().unwrap().clone()
    }

    fn put(&self, user: User) -> Result<(), String> {
        let mut all = self.0.lock().unwrap();
        all.retain(|each| each.id != user.id);
        all.push(user);
        Ok(())
    }

    fn remove(&self, id: &str) -> Result<(), String> {
        self.0.lock().unwrap().retain(|each| each.id != id);
        Ok(())
    }

    fn fresh_id(&self) -> Result<String, String> {
        Ok(format!("u{}", self.0.lock().unwrap().len() + 1))
    }
}

fn asked(kept: &Kept, method: &str, path: &str, body: &str) -> (u16, Value) {
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    let asked = Asked {
        method,
        path: &format!("/scim/v2{path}"),
        query,
        body: body.as_bytes(),
    };
    let (status, value) = answer(kept, &asked);
    (status, value.unwrap_or(Value::Null))
}

const ANA: &str =
    r#"{"userName":"ana@acme.com","externalId":"42","displayName":"Ana","active":true}"#;

#[test]
fn a_directory_creates_finds_disables_and_removes_a_person() {
    let kept = Kept::default();
    let (status, made) = asked(&kept, "POST", "/Users", ANA);
    assert_eq!(
        (status, made.get("id").unwrap().as_str()),
        (201, Some("u1"))
    );
    assert_eq!(asked(&kept, "POST", "/Users", ANA).0, 409);
    let filter = "/Users?filter=userName%20eq%20%22ANA%40acme.com%22&count=1";
    let (_, found) = asked(&kept, "GET", filter, "");
    assert_eq!(found.get("totalResults").unwrap().as_f64(), Some(1.0));
    let (_, none) = asked(&kept, "GET", "/Users?filter=userName+eq+%22bia%22", "");
    assert_eq!(none.get("totalResults").unwrap().as_f64(), Some(0.0));
    for off in [
        r#"{"Operations":[{"op":"Replace","path":"active","value":"False"}]}"#,
        r#"{"Operations":[{"op":"replace","value":{"active":false}}]}"#,
    ] {
        kept.0.lock().unwrap()[0].active = true;
        assert_eq!(asked(&kept, "PATCH", "/Users/u1", off).0, 200);
        assert!(!kept.all()[0].active, "{off}");
    }
    assert_eq!(asked(&kept, "PUT", "/Users/u1", ANA).0, 200);
    assert!(kept.all()[0].active);
    assert_eq!(asked(&kept, "DELETE", "/Users/u1", "").0, 204);
    assert_eq!(asked(&kept, "GET", "/Users/u1", "").0, 404);
}

#[test]
fn what_it_does_not_understand_is_refused_and_changes_nothing() {
    let kept = Kept::default();
    asked(&kept, "POST", "/Users", ANA);
    let before = kept.all();
    for (method, path, body) in [
        ("POST", "/Users", "{}"),
        ("POST", "/Users", "[1]"),
        ("PATCH", "/Users/u1", "{}"),
        (
            "PATCH",
            "/Users/u1",
            r#"{"Operations":[{"op":"replace","path":"active","value":"x"}]}"#,
        ),
        ("GET", "/Users?filter=userName%20co%20%22a%22", ""),
        ("POST", "/Groups", "{}"),
        ("GET", "/../secret", ""),
    ] {
        assert!(
            asked(&kept, method, path, body).0 >= 400,
            "{method} {path} {body}"
        );
    }
    assert_eq!(kept.all(), before);
    assert_eq!(asked(&kept, "GET", "/Groups", "").0, 200);
}
