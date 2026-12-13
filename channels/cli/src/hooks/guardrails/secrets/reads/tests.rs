use super::reads;

fn read(command: &str) -> Vec<String> {
    reads(command, "/work/app", "/home/me")
}

#[test]
fn a_word_is_read_whole_and_by_the_parts_after_equals_colon_comma_and_at() {
    assert_eq!(
        read("tool --data=@a.txt b:c"),
        [
            "/work/app/a.txt",
            "/work/app/b:c",
            "/work/app/b",
            "/work/app/c"
        ]
    );
}

#[test]
fn the_home_and_a_change_of_folder_are_followed_and_globs_are_patterns() {
    assert_eq!(read("cat ~/x $HOME/y"), ["/home/me/x", "/home/me/y"]);
    assert_eq!(read("cd sub && cat ../a *.pem"), ["/work/app/a"]);
    assert!(reads("cat ~/x", "/work/app", "").is_empty());
}

#[test]
fn data_words_are_not_read() {
    assert!(read("echo a b > c").is_empty());
    assert!(read("git commit -m a").is_empty());
    assert_eq!(read("grep pattern file"), ["/work/app/file"]);
    assert_eq!(read("cp a b"), ["/work/app/a"]);
    assert_eq!(read("sh -c 'cat a'"), ["/work/app/a"]);
    assert_eq!(read("bash -lc \"cat b\""), ["/work/app/b"]);
}
