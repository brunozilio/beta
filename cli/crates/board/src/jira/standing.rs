use super::Tracker;
use crate::settings::Jira;
use crate::value::{list, text};
use crate::web::encoded;
use json::Value;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Standing {
    pub status: String,
    pub category: String,
    pub comments: Vec<String>,
}

impl Tracker {
    pub fn standing(&self, jira: &Jira, key: &str) -> Result<Standing, String> {
        let path = format!("/rest/api/2/issue/{}?fields=status,comment", encoded(key));
        let raw = self.call(jira, &path, None)?;
        let null = Value::Null;
        let fields = raw.get("fields").unwrap_or(&null);
        let status = fields.get("status").unwrap_or(&null);
        let category = status.get("statusCategory").unwrap_or(&null);
        let comments = fields.get("comment").unwrap_or(&null);
        let comments = list(comments, "comments").iter();
        Ok(Standing {
            status: text(status, "name").to_string(),
            category: text(category, "key").to_string(),
            comments: comments
                .map(|comment| text(comment, "body").to_string())
                .collect(),
        })
    }
}
