use crate::front::Front;
use crate::ports::{Files, Http, Shell};
use json::Value;
use json::schema::Schema;

pub struct ToolCtx<'a> {
    pub root: &'a str,
    pub files: &'a dyn Files,
    pub shell: &'a dyn Shell,
    pub front: &'a dyn Front,
    pub http: &'a dyn Http,
}

pub trait Tool {
    fn name(&self) -> &'static str;

    fn description(&self) -> &'static str;

    fn schema(&self) -> Schema;

    fn read_only(&self) -> bool;

    fn edits(&self) -> bool {
        !self.read_only()
    }

    fn run(&self, ctx: &ToolCtx, args: &Value) -> Result<String, String>;

    fn paths(&self, _args: &Value) -> Vec<String> {
        Vec::new()
    }

    fn preview(&self, _ctx: &ToolCtx, _args: &Value) -> Option<String> {
        None
    }
}

pub fn text<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{key} is missing; pass it as a string"))
}

#[cfg(test)]
mod tests {
    use super::text;
    use json::parse;

    #[test]
    fn text_reads_a_string_argument_and_names_the_missing_one() {
        let args = parse(r#"{"path":"a.rs","limit":3}"#).unwrap();
        assert_eq!(text(&args, "path"), Ok("a.rs"));
        assert_eq!(
            text(&args, "limit"),
            Err("limit is missing; pass it as a string".to_string())
        );
    }
}
