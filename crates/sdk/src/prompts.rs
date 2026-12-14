#[derive(Debug, Clone, Copy)]
pub struct Prompts {
    pub summarizer: &'static str,
    pub summarize: &'static str,
    pub advisor_guidance: &'static str,
    pub advisor_off: &'static str,
    pub fetched: &'static str,
    pub language: &'static str,
    pub advisor: &'static str,
}
