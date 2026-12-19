use super::{ANY, BRACE, GLOB, Token, tokens};

fn words(command: &str) -> Vec<String> {
    let shown = tokens(command).into_iter().map(|token| match token {
        Token::Word(word) => word,
        Token::Break => "|".to_string(),
        Token::ReadFrom => "<".to_string(),
        Token::NotRead => ">".to_string(),
    });
    shown.collect()
}

#[test]
fn quotes_join_their_text_into_one_word_and_punctuation_breaks_commands() {
    assert_eq!(
        words("git commit -m \"rotate the .env keys\" && git push"),
        [
            "git",
            "commit",
            "-m",
            "rotate the .env keys",
            "|",
            "|",
            "git",
            "push"
        ]
    );
    assert_eq!(words("cat 'my file' a\\ b"), ["cat", "my file", "a b"]);
}

#[test]
fn a_substitution_is_a_command_of_its_own_even_inside_double_quotes() {
    assert_eq!(
        words("echo \"key: $(cat .env) and `cat x`\" done"),
        [
            "echo", "key: ", "|", "cat", ".env", "|", " and ", "|", "cat", "x", "|", "done"
        ]
    );
    assert_eq!(words("X=$(cat .env)"), ["X=", "|", "cat", ".env", "|"]);
}

#[test]
fn redirections_mark_the_next_word_and_drop_their_descriptor() {
    assert_eq!(
        words("cmd 2>&1 >> log < in &> all <<< text"),
        [
            "cmd", ">", "1", ">", "log", "<", "in", ">", "all", ">", "text"
        ]
    );
}

#[test]
fn the_body_of_a_heredoc_and_a_comment_are_left_out() {
    let command = "cat > .gitignore <<'EOF'\n.env\nsecrets/\nEOF\nls # cat .env\n";
    assert_eq!(words(command), ["cat", ">", ".gitignore", "|", "ls", "|"]);
    let message = "git commit -m \"$(cat <<EOF\nrotate .env\nEOF\n)\"";
    assert_eq!(
        words(message),
        ["git", "commit", "-m", "|", "cat", "|", "|"]
    );
}

#[test]
fn an_empty_quoted_word_is_still_a_word() {
    assert_eq!(words("grep '' .env"), ["grep", "", ".env"]);
    assert_eq!(words("grep \"\" .env"), ["grep", "", ".env"]);
}

#[test]
fn what_the_shell_would_expand_is_marked_and_a_quoted_one_stays_text() {
    let marked = |text: &str| text.replace('G', &GLOB.to_string());
    assert_eq!(
        words("cat .en* .e[n]v ?x '*.pem' \\*"),
        [
            "cat",
            &marked(".enG"),
            &marked(".eGv"),
            &marked("Gx"),
            "*.pem",
            "*"
        ]
    );
    assert_eq!(
        words("cat $PWD/.env \"${ROOT}/x\" '$A' $1"),
        [
            "cat",
            &format!("{ANY}/.env"),
            &format!("{ANY}/x"),
            "$A",
            &ANY.to_string()
        ]
    );
    assert_eq!(
        words("cat .en{v,v} {} { x; }"),
        ["cat", &format!(".en{BRACE}"), "{}", "{", "x", "|", "}"]
    );
    assert_eq!(
        words("cat $HOME/x ${HOME}/y [ -f a ]"),
        ["cat", "$HOME/x", "${HOME}/y", "[", "-f", "a", "]"]
    );
    assert_eq!(
        words("git commit $'--no-verify' $\"-n\""),
        ["git", "commit", "--no-verify", "-n"]
    );
}
