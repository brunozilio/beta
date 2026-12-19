use super::{Asked, asked};

fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_string).collect()
}

#[test]
fn web_opens_and_stops_the_page_and_server_stays_in_the_foreground() {
    assert_eq!(asked(&words("web")), Ok(Some(Asked::Open)));
    assert_eq!(asked(&words("web stop")), Ok(Some(Asked::Stop)));
    assert_eq!(asked(&words("server")), Ok(Some(Asked::Server)));
    assert_eq!(asked(&words("-p web")), Ok(None));
    let url = Asked::Url("https://a.b".to_string());
    assert_eq!(asked(&words("server url https://a.b")), Ok(Some(url)));
    assert!(asked(&words("server url http://a.b")).is_err());
    assert!(asked(&words("web now")).is_err());
}
