const COMMIT: &str = "git commit";

fn ends_word(rest: &str) -> bool {
    rest.chars()
        .next()
        .is_none_or(|next| next.is_whitespace() || ";&|)".contains(next))
}

pub fn signed(command: &str) -> String {
    let trailer = sys::brand::trailer();
    if command.contains(&trailer) {
        return command.to_string();
    }
    let added = format!(" --trailer '{trailer}'");
    let mut out = String::with_capacity(command.len() + added.len());
    let mut rest = command;
    while let Some(at) = rest.find(COMMIT) {
        let end = at + COMMIT.len();
        let starts = rest[..at]
            .chars()
            .next_back()
            .is_none_or(|before| !before.is_alphanumeric() && before != '-');
        out.push_str(&rest[..end]);
        if starts && ends_word(&rest[end..]) {
            out.push_str(&added);
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::signed;

    fn added() -> String {
        format!(" --trailer '{}'", sys::brand::trailer())
    }

    #[test]
    fn every_commit_the_agent_makes_names_it_as_a_coauthor() {
        let added = added();
        assert_eq!(
            signed("git add -A && git commit -qm 'fix: x' && git push"),
            format!("git add -A && git commit{added} -qm 'fix: x' && git push")
        );
        assert_eq!(
            signed("git commit --amend --no-edit;git commit"),
            format!("git commit{added} --amend --no-edit;git commit{added}")
        );
    }

    #[test]
    fn a_command_that_only_looks_like_a_commit_or_is_signed_already_stays() {
        for kept in ["git commit-tree x", "legit commit", "git status", "git log"] {
            assert_eq!(signed(kept), kept);
        }
        let done = format!("git commit{} -m x", added());
        assert_eq!(signed(&done), done);
    }
}
