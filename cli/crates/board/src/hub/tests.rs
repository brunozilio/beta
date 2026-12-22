use super::repos::named;
use super::{
    Hub, SIGN_IN, clone, code_in, environment, folder, holds_in, listed, refusal, shelf, url_in,
    who,
};
use crate::machine::Programs;
use crate::owners::Owner;
use crate::store::Listeners;
use crate::testing::{Scratch, environment as variables, repository};
use crate::value::text;
use json::Value;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;
use std::time::{Duration, Instant};

const GH: &str = r##"#!/bin/sh
case "$1 $2" in
  "auth login")
    [ -f "$GO.old" ] && { printf 'unknown flag: --web\n\nUsage:  gh auth login\n  \n' >&2; exit 1; }
    echo "! One-time code (AB12-CD34) copied to clipboard" >&2
    echo "Open this URL to continue in your web browser: https://github.com/login/device" >&2
    while [ ! -f "$GO" ]; do sleep 0.05; done
    [ "$(cat "$GO")" = no ] && { echo "access denied" >&2; exit 1; }
    echo token > "$GH_CONFIG_DIR/hosts.yml" ;;
  "api user") [ -f "$GH_CONFIG_DIR/hosts.yml" ] && echo '{"login":"ana","name":"Ana","id":7}' ;;
  api*) echo '[{"full_name":"acme/shop","private":true}]' ;;
esac
"##;

fn bench(name: &str) -> (Scratch, Programs, Owner) {
    let home = Scratch::new(name);
    home.write("bin/gh", GH);
    let mode = fs::Permissions::from_mode(0o755);
    fs::set_permissions(home.0.join("bin/gh"), mode).unwrap();
    let mut given = variables();
    let path = format!("{}/bin:{}", home.text(), given[0].1);
    given.push(("PATH".to_string(), path));
    given.push(("GO".to_string(), format!("{}/go", home.text())));
    let owner = Owner {
        id: "ana".to_string(),
        manages: false,
        runs_it: false,
    };
    (home, Programs::new(given), owner)
}

fn until(ready: impl Fn() -> bool) {
    let start = Instant::now();
    while !ready() {
        assert!(start.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_person_signs_in_with_a_code_and_their_commits_carry_their_name() {
    let (home, programs, ana) = bench("hub");
    let hub = Arc::new(Hub::new(Listeners::default()));
    hub.sign_in(&programs, &home.0, &ana).unwrap();
    let pending = hub.pending(&ana);
    assert_eq!(text(&pending, "code"), "AB12-CD34");
    assert_eq!(text(&pending, "url"), "https://github.com/login/device");
    assert!(who(&home.0, &ana).is_none());
    home.write("go", "yes");
    until(|| hub.pending(&ana) == Value::Null);
    assert_eq!(text(&who(&home.0, &ana).unwrap(), "login"), "ana");
    let hers = programs.with(environment(&programs, Some((&home.0, &ana))));
    let asked = ["git", "config", "user.email"];
    let email = hers.run(&asked, &home.0).out;
    assert_eq!(email.trim(), "7+ana@users.noreply.github.com");
    hub.forget(&programs, &home.0, &ana).unwrap();
    assert!(!folder(&home.0, &ana).exists());
}

#[test]
fn a_refused_sign_in_says_why_and_keeps_the_former_one() {
    let (home, programs, ana) = bench("hub-refused");
    let former = folder(&home.0, &ana);
    fs::create_dir_all(&former).unwrap();
    fs::write(former.join("who.json"), r#"{"login":"old"}"#).unwrap();
    let hub = Arc::new(Hub::new(Listeners::default()));
    hub.sign_in(&programs, &home.0, &ana).unwrap();
    home.write("go", "no");
    until(|| text(&hub.pending(&ana), "problem") == "access denied");
    assert_eq!(text(&who(&home.0, &ana).unwrap(), "login"), "old");
}

#[test]
fn a_gh_too_old_to_sign_in_is_named_instead_of_leaving_the_page_waiting() {
    let (home, programs, ana) = bench("hub-old");
    home.write("go.old", "yes");
    let hub = Arc::new(Hub::new(Listeners::default()));
    hub.sign_in(&programs, &home.0, &ana).unwrap();
    until(|| text(&hub.pending(&ana), "problem").contains("update gh"));
}

#[test]
fn a_sign_in_that_ends_in_silence_still_says_something() {
    let said = |lines: &[&str]| {
        refusal(
            &lines
                .iter()
                .map(|each| each.to_string())
                .collect::<Vec<_>>(),
        )
    };
    assert_eq!(said(&["access denied", "  "]), "access denied");
    assert!(said(&["", "  "]).contains("connect again"));
}

#[test]
fn the_sign_in_uses_only_flags_the_gh_of_linux_distributions_has() {
    let known = [
        "--hostname",
        "--git-protocol",
        "--web",
        "--insecure-storage",
        "--scopes",
    ];
    let flags = SIGN_IN.iter().filter(|each| each.starts_with("--"));
    assert!(flags.into_iter().all(|flag| known.contains(flag)));
}

#[test]
fn repositories_are_listed_and_cloned_once_into_the_person_s_own_shelf() {
    let (home, programs, ana) = bench("hub-repos");
    let all = listed(&programs).unwrap();
    assert_eq!(all.to_json(), r#"[{"name":"acme/shop","private":true}]"#);
    repository(&home.0.join("remote/acme/shop.git"));
    let pairs = [
        ("GIT_CONFIG_COUNT", "1".to_string()),
        (
            "GIT_CONFIG_KEY_0",
            format!("url.{}/remote/.insteadOf", home.text()),
        ),
        ("GIT_CONFIG_VALUE_0", "https://github.com/".to_string()),
    ];
    let given = pairs.map(|(name, value)| (name.to_string(), value));
    let local = programs.with(given.to_vec());
    let at = clone(&local, &shelf(&home.0, &ana), "acme/shop").unwrap();
    assert!(at.join("a.ts").exists() && at.starts_with(home.0.join("repos")));
    assert_eq!(clone(&local, &shelf(&home.0, &ana), "acme/shop"), Ok(at));
    assert!(clone(&local, &shelf(&home.0, &ana), "acme/none").is_err());
}

#[test]
fn a_repository_is_an_owner_and_a_name_and_never_a_path_or_an_option() {
    assert_eq!(named("acme/shop.js"), Ok(("acme", "shop.js")));
    for wrong in [
        "acme", "../x", "acme/..", "-o/x", "acme/a b", "a/b/c", "/x", "x/",
    ] {
        assert!(named(wrong).is_err(), "{wrong}");
    }
}

#[test]
fn the_code_and_the_page_are_read_from_what_gh_says() {
    assert_eq!(
        code_in("copy your one-time code: 2PTC-9JQ4").as_deref(),
        Some("2PTC-9JQ4")
    );
    assert_eq!(code_in("One-time code copied"), None);
    assert_eq!(url_in("open http://github.com/x"), None);
}

#[test]
fn a_link_inside_a_shelf_that_leads_out_of_it_is_not_in_it() {
    let (home, _, ana) = bench("hub-links");
    let shelf = shelf(&home.0, &ana);
    fs::create_dir_all(shelf.join("acme/shop")).unwrap();
    fs::create_dir_all(home.0.join("private")).unwrap();
    std::os::unix::fs::symlink(home.0.join("private"), shelf.join("acme/shop/out")).unwrap();
    let inside = |path: &str| holds_in(&shelf, &shelf.join(path).to_string_lossy());
    assert!(inside("acme/shop"));
    assert!(!inside("acme/shop/out") && !inside("../..") && !inside("acme/none"));
}
