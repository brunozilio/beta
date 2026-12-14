use super::{hash_comment, rust_comment};

#[test]
fn comments_are_found_and_text_that_looks_like_one_is_not() {
    assert_eq!(rust_comment("fn a() {}\n// note\n"), Some(2));
    assert_eq!(rust_comment("fn a() {} /* note */"), Some(1));
    assert_eq!(rust_comment("let x = 1; /// doc"), Some(1));
    let fine = "let a = \"https://x.test\";\nlet b = r#\"// \" /* \"#;\nlet c = ('/', '\\'', '\"');\nfn d<'a>(e: &'a str) -> u8 { 4 / 2 }\n";
    assert_eq!(rust_comment(fine), None);
    assert_eq!(hash_comment("#!/bin/sh\necho \"# no\" '#'\n"), None);
    assert_eq!(hash_comment("a = 1\nb = 2 # note\n"), Some(2));
    assert_eq!(hash_comment("a = 1\n#!/bin/sh\n"), Some(2));
}
