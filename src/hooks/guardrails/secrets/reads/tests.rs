use super::reads;
use crate::hooks::guardrails::secrets::lexer::LOOSE;

fn read(command: &str) -> Vec<String> {
    reads(command, "/work/app", "/home/me").paths
}

fn patterns(command: &str) -> Vec<String> {
    let shown = |pattern: String| pattern.replace(LOOSE, "*");
    let read = reads(command, "/work/app", "/home/me");
    read.patterns.into_iter().map(shown).collect()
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
    assert!(reads("cat ~/x", "/work/app", "").paths.is_empty());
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

#[test]
fn a_word_the_shell_expands_is_a_pattern_from_the_folder_it_would_be_read_in() {
    assert_eq!(
        patterns("cat .en* .e[n]v"),
        ["/work/app/.en*", "/work/app/.e*v"]
    );
    assert_eq!(patterns("cat $PWD/.env"), ["/work/app/.env"]);
    assert_eq!(patterns("cat .en{v,v}"), ["/work/app/.en*"]);
    assert_eq!(
        patterns("cd sub && cat ../a *.pem"),
        ["/work/app/sub/*.pem"]
    );
    assert!(patterns("cat $FILE \"$A/$B\"").is_empty());
    assert!(patterns("find . -name '*.pem'").is_empty());
}

#[test]
fn an_empty_pattern_and_names_piped_into_xargs_still_name_the_files_read() {
    assert_eq!(read("grep '' .env"), ["/work/app/.env"]);
    assert_eq!(read("echo .env | xargs cat"), ["/work/app/.env"]);
    assert_eq!(
        read("find . -name .env | xargs cat"),
        ["/work/app", "/work/app/.env"]
    );
    assert!(read("echo .env | xargs ls -la").is_empty());
    assert!(read("echo .env; ls | xargs cat").is_empty());
}
