use super::Team;
use std::fs;
use std::os::unix::fs::symlink;

#[test]
fn only_what_is_really_under_a_team_folder_is_held() {
    let base = std::env::temp_dir().join(format!("remote-team-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    for folder in ["work/site", "work/.hidden", "workshop", "secret"] {
        fs::create_dir_all(base.join(folder)).unwrap();
    }
    symlink(base.join("secret"), base.join("work/link")).unwrap();
    let path = |name: &str| base.join(name).to_string_lossy().into_owned();
    let team = Team {
        private: true,
        folders: vec![path("work")],
    };
    assert!(team.holds(&path("work")) && team.holds(&path("work/site")));
    for out in [
        "workshop",
        "secret",
        "work/link",
        "work/../secret",
        "work/none",
    ] {
        assert!(!team.holds(&path(out)), "{out}");
    }
    let offered = team.offered();
    assert!(offered.contains(&path("work/site")) && !offered.contains(&path("work/.hidden")));
    assert!(!Team::default().holds("/"));
}
