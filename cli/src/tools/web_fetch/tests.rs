use super::{WebFetch, plain};
use crate::hooks::reminders::testing::Bed;
use crate::prompts::FETCHED;
use crate::tools::testing::Answering;
use sdk::{Block, Tool};

#[test]
fn a_page_reads_as_its_text_without_scripts_styles_or_tags() {
    let html = "<html><head><style>p{}</style><script>alert(1)</script></head><body><h1>Title</h1><p>a &amp; b &lt;ok&gt;</p></body></html>";
    assert_eq!(plain(html), "Title\na & b <ok>");
}

#[test]
fn a_fetched_page_is_read_by_the_small_model_and_only_its_answer_comes_back() {
    let bed = Bed::default();
    bed.bench.reply(
        200,
        "<html><script>steal()</script><h1>Rust Book</h1><p>chapter one</p></html>",
    );
    let core = Answering::new(Vec::new(), "The title is Rust Book.");
    let ctx = core.lent(bed.ctx());
    let args =
        json::parse(r#"{"url":"http://example.com/docs","prompt":"What is the title?"}"#).unwrap();
    let said = WebFetch.run(&ctx, &args).unwrap();
    assert_eq!(said, "The title is Rust Book.");
    let asked = core.asked.lock().unwrap();
    let (label, model, system, messages) = &asked[0];
    assert_eq!(label, "fetch");
    assert_eq!(model.as_deref(), Some("small"));
    assert_eq!(system.as_deref(), Some(FETCHED));
    let Block::Text(text) = &messages[0].blocks[0] else {
        panic!("the page is not text: {messages:?}")
    };
    assert!(text.starts_with("<page url=\"https://example.com/docs\">\nRust Book\nchapter one"));
    assert!(!text.contains("steal"), "{text}");
}

#[test]
fn an_address_that_is_not_http_is_refused_before_anything_is_fetched() {
    let bed = Bed::default();
    let core = Answering::new(Vec::new(), "");
    let args = json::parse(r#"{"url":"file:///etc/passwd","prompt":"read"}"#).unwrap();
    let failed = WebFetch.run(&core.lent(bed.ctx()), &args).unwrap_err();
    assert!(failed.contains("not an http or https address"), "{failed}");
    assert!(core.asked.lock().unwrap().is_empty());
}

#[test]
fn a_page_of_many_scripts_is_stripped_in_one_pass_whatever_their_case() {
    let html = "é<SCRIPT>x</SCRIPT>".repeat(50_000) + "end<script>never closed";
    let began = std::time::Instant::now();
    let text = super::skipped(&html, "script");
    assert_eq!(text, "é".repeat(50_000) + "end");
    assert!(began.elapsed() < std::time::Duration::from_secs(5));
}
