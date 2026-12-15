use super::lock;
use sdk::ports::Files;
use std::sync::OnceLock;

static ME: OnceLock<String> = OnceLock::new();

pub(super) fn me() -> &'static str {
    ME.get_or_init(lock::token)
}

fn owner_path(conversation: &str) -> String {
    let stem = conversation.strip_suffix(".jsonl").unwrap_or(conversation);
    format!("{stem}.owner")
}

fn taken_over(id: &str) -> String {
    format!(
        "the conversation {id} was opened by another session, which saves it now; this session stopped saving it so that neither drops the other's messages. Carry on there, or run /resume {id} here to take it back"
    )
}

pub(super) fn claim(files: &dyn Files, conversation: &str, who: &str) -> Result<(), String> {
    lock::locked(files, conversation, || {
        files.write_private(&owner_path(conversation), who)
    })
}

pub(super) fn held<T>(
    files: &dyn Files,
    conversation: &str,
    id: &str,
    who: &str,
    work: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    lock::locked(files, conversation, || {
        let path = owner_path(conversation);
        let owner = files.read(&path).unwrap_or_default();
        match owner.trim() {
            "" => files.write_private(&path, who)?,
            mine if mine == who => {}
            _ => return Err(taken_over(id)),
        }
        work()
    })
}

#[cfg(test)]
mod tests;
