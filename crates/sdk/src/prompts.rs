#[derive(Debug, Clone, Copy)]
pub struct Prompts {
    pub summarizer: &'static str,
    pub summarize: &'static str,
    pub advisor_guidance: &'static str,
    pub advisor_off: &'static str,
    pub fetched: &'static str,
    pub language: &'static str,
    pub advisor: &'static str,
    pub namer: &'static str,
    pub recap: &'static str,
    pub suggester: &'static str,
    pub commander: &'static str,
    pub observer: &'static str,
}
