use super::Spec;
use local::capture::Shot;
use local::sandbox::Posture;

pub(crate) fn spec() -> Spec {
    Spec {
        task: "t-1".to_string(),
        image: "buildpack-deps:stable".to_string(),
        user: "501:20".to_string(),
        folders: vec!["/srv/task".to_string()],
        folder: "/srv/task/repo".to_string(),
        script: "eval \"$1\"".to_string(),
        command: "ls".to_string(),
        env: vec![("CI".to_string(), "1".to_string())],
        ..Spec::default()
    }
}

#[test]
fn a_command_crosses_whole() {
    assert_eq!(Spec::read(&spec().value()).unwrap(), spec());
}

#[test]
fn a_command_that_could_reach_the_worker_s_own_machine_is_refused() {
    let odd: [fn(&mut Spec); 8] = [
        |spec| spec.image = "--privileged".to_string(),
        |spec| spec.image = String::new(),
        |spec| spec.task = "../x".to_string(),
        |spec| spec.user = "root".to_string(),
        |spec| spec.folders = vec!["/srv,source=/".to_string()],
        |spec| spec.folders = vec!["/srv/../etc".to_string()],
        |spec| spec.folders = Vec::new(),
        |spec| spec.env = vec![("--volume".to_string(), "/:/x".to_string())],
    ];
    for change in odd {
        let mut asked = spec();
        change(&mut asked);
        assert!(Spec::read(&asked.value()).is_err(), "{asked:?}");
    }
}

fn draft() -> Spec {
    Spec {
        posture: Posture::Draft,
        shot: Some(Shot {
            port: 5173,
            path: "/a?p=1".to_string(),
            width: 1280,
            height: 800,
        }),
        ..spec()
    }
}

#[test]
fn a_draft_crosses_whole_and_an_older_worker_reads_it_as_frozen() {
    let told = draft().value();
    assert_eq!(Spec::read(&told).unwrap(), draft());
    assert_eq!(told.get("frozen"), Some(&json::Value::Bool(true)));
}

#[test]
fn a_picture_is_taken_only_in_a_draft_and_of_a_page_there() {
    let odd: [fn(&mut Spec); 2] = [
        |spec| spec.posture = Posture::Open,
        |spec| spec.shot.as_mut().unwrap().path = "@evil.example".to_string(),
    ];
    for change in odd {
        let mut asked = draft();
        change(&mut asked);
        assert!(Spec::read(&asked.value()).is_err(), "{asked:?}");
    }
}
