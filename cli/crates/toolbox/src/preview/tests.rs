use super::{LARGEST, checked, without_meta};

#[test]
fn only_whole_meta_tags_are_taken_out() {
    for (html, left) in [
        ("<meta charset=\"utf-8\"><p>é</p>", "<p>é</p>"),
        ("é<META\nname='a' content='b > c'/>ã", "éã"),
        ("<meta><meta name=x>", ""),
        ("<metal></metal><p>meta</p>", "<metal></metal><p>meta</p>"),
        ("<p>1 < 2</p><meta name=x", "<p>1 < 2</p><meta name=x"),
        ("<meta content=\"a><p>b</p>", "<meta content=\"a><p>b</p>"),
        (
            "<title>a</title><meta><style>a>b{}</style><meta>",
            "<title>a</title><style>a>b{}</style>",
        ),
        ("<!-- <style> --><meta><p>b</p>", "<!-- <style> --><p>b</p>"),
        ("<!-- it's <b --><meta><p>b</p>", "<!-- it's <b --><p>b</p>"),
        ("<!-- <meta> --><p>b</p>", "<p>b</p>"),
        ("<!-- <meta charset=utf-8 --><p>b</p>", "<p>b</p>"),
        ("<!--><p>b</p><meta><!-- c -->", "<!--><p>b</p><!-- c -->"),
        ("<style>a{}</style\n><meta>", "<style>a{}</style\n>"),
        (
            "<svg><title/></svg><meta><p>b</p>",
            "<svg><title/></svg><p>b</p>",
        ),
        (
            "<svg><svg></svg><style a='b' /></svg><meta>",
            "<svg><svg></svg><style a='b' /></svg>",
        ),
        (
            "<svg><text><![CDATA[a <b]]></text></svg><meta>",
            "<svg><text><![CDATA[a <b]]></text></svg>",
        ),
    ] {
        assert_eq!(without_meta(html), left, "{html}");
    }
}

#[test]
fn a_meta_tag_left_open_or_written_as_text_stays_and_is_refused() {
    for html in [
        "<meta charset=utf-8<p>Text</p>",
        "<meta charset=utf-8 <style>p{}</style>",
        "<style>p::after{content:'<meta>'}</style>",
        "<STYLE>p::after{content:'<meta>'}</STYLE>",
        "<title><meta></title>",
        "<textarea><meta></textarea>",
        "<textarea></textareaX><meta></textarea>",
        "<textarea></textarea-x><meta></textarea>",
        "<textarea></textarea_x><meta></textarea>",
        "<!-- <meta>",
        "<title/><meta></title>",
        "<svg></svg><textarea/><meta></textarea>",
        "<svg/><textarea/><meta></textarea>",
        "<svg><text><![CDATA[Use <meta> here]]></text></svg>",
        "<svg><text><![CDATA[Use <meta> here",
        "<p title=\"<meta>\">a</p>",
    ] {
        assert_eq!(without_meta(html), html);
        assert!(checked(html).unwrap_err().contains("<meta>"), "{html}");
    }
}

#[test]
fn plain_markup_with_its_own_style_and_drawings_is_a_preview() {
    let html = "<style>.a{color:red}</style><formula-like></formula-like><svg><path d='M0 0'/></svg><p>1 < 2</p>";
    assert_eq!(checked(html), Ok(html));
    assert!(checked("<p>the script of the base form</p>").is_ok());
}

#[test]
fn what_could_run_load_send_or_leave_is_refused_by_name() {
    for html in [
        "<script>1</script>",
        "<p><SCRIPT\nsrc=x>",
        "<link rel=dns-prefetch href=//x>",
        "<meta http-equiv=refresh content=0>",
        "<base href=//x>",
        "<iframe srcdoc=x>",
        "<object data=x>",
        "<embed src=x>",
        "<form/action=//x>",
        "<svg><script/>",
        "<script",
    ] {
        let why = checked(html).unwrap_err();
        assert!(why.contains("keep to plain HTML"), "{html}: {why}");
    }
}

#[test]
fn an_empty_or_a_huge_one_is_refused() {
    assert!(checked(" \n").unwrap_err().contains("empty"));
    assert!(checked(&"a".repeat(LARGEST)).is_ok());
    let why = checked(&"a".repeat(LARGEST + 1)).unwrap_err();
    assert!(why.contains("make it smaller"));
}
