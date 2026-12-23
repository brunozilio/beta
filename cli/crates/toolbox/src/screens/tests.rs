use super::screen;

#[test]
fn a_file_that_draws_an_interface_is_a_screen_whatever_its_folder_or_case() {
    for path in [
        "web/Toggle.tsx",
        "app.vue",
        "a/b/page.HTML",
        "page/review.css",
    ] {
        assert!(screen(path), "{path}");
    }
}

#[test]
fn code_tests_and_stories_are_not_screens() {
    for path in [
        "api/vault.ts",
        "page/review.js",
        "web/Toggle.test.tsx",
        "web/Toggle.stories.tsx",
        "web/__tests__/Toggle.tsx",
        "test/page.html",
        "css",
    ] {
        assert!(!screen(path), "{path}");
    }
}
