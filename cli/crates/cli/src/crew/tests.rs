use super::{Asked, address, asked};

fn words(line: &str) -> Vec<String> {
    line.split(' ').map(str::to_string).collect()
}

#[test]
fn a_server_is_named_by_its_address_alone() {
    assert_eq!(
        address("beta.example.com/").unwrap(),
        "https://beta.example.com"
    );
    assert_eq!(
        address("http://127.0.0.1:80").unwrap(),
        "http://127.0.0.1:80"
    );
    for odd in ["http://beta.example.com", "https://beta.example.com/x", ""] {
        assert!(address(odd).is_err(), "{odd}");
    }
}

#[test]
fn a_worker_connects_with_a_key_goes_on_or_leaves() {
    let given = asked(&words("worker connect a.test --key k1")).unwrap();
    assert!(
        matches!(given, Some(Asked::Connect(at, Some(key))) if at == "https://a.test" && key == "k1")
    );
    assert!(matches!(
        asked(&words("worker")).unwrap(),
        Some(Asked::Resume)
    ));
    assert!(matches!(
        asked(&words("worker disconnect")).unwrap(),
        Some(Asked::Disconnect)
    ));
    assert!(asked(&words("worker dance")).is_err());
    assert!(asked(&words("server")).unwrap().is_none());
}

#[test]
fn a_picture_asked_by_the_sandbox_is_read_back_whole() {
    let words = |shot: &[&str]| -> Vec<String> {
        let first = ["w1", "Mac", "/", "/", "image", "", "", "--draft", "--shot"];
        let all = first.iter().chain(shot);
        all.map(|word| (*word).to_string()).collect()
    };
    let read = super::errand::read(&words(&["5173", "/a?p=1", "1280", "800"])).unwrap();
    let shot = read.spec.shot.unwrap();
    assert_eq!(read.spec.posture, local::sandbox::Posture::Draft);
    assert_eq!((shot.port, shot.path.as_str()), (5173, "/a?p=1"));
    assert_eq!((shot.width, shot.height), (1280, 800));
    assert!(super::errand::read(&words(&["5173", "//x y", "1280", "800"])).is_err());
    assert!(super::errand::read(&words(&["5173"])).is_err());
}
