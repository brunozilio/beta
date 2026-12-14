use super::for_curl;

#[test]
fn a_wildcard_domain_becomes_the_dot_suffix_curl_understands() {
    assert_eq!(
        for_curl("localhost,*.empresa.com.br, 10.0.0.1"),
        "localhost,.empresa.com.br,10.0.0.1"
    );
}

#[test]
fn the_separators_of_other_tools_become_commas_and_a_lone_star_stays() {
    assert_eq!(
        for_curl("a.corp;*.b.corp|c.corp d.corp"),
        "a.corp,.b.corp,c.corp,d.corp"
    );
    assert_eq!(for_curl("*"), "*");
    assert_eq!(for_curl(".corp,localhost"), ".corp,localhost");
}
