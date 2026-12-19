use json::Value;

use crate::hub::{BrowserInfo, Resolved};
use crate::value::{object, string};

pub(super) fn browsers_json(browsers: &[BrowserInfo]) -> Value {
    Value::Array(browsers.iter().map(BrowserInfo::to_json).collect())
}

pub(super) fn browsers_of(value: &Value) -> Vec<BrowserInfo> {
    value
        .as_array()
        .unwrap_or(&[])
        .iter()
        .filter_map(BrowserInfo::from_json)
        .collect()
}

pub(super) fn resolved_json(resolved: &Resolved) -> Value {
    match resolved {
        Resolved::Browser(device) => object(vec![("browser", string(device))]),
        Resolved::NoneConnected => object(vec![]),
        Resolved::Several(browsers) => object(vec![("several", browsers_json(browsers))]),
    }
}

pub(super) fn resolved_of(value: &Value) -> Resolved {
    if let Some(device) = value.get("browser").and_then(Value::as_str) {
        return Resolved::Browser(device.to_string());
    }
    match value.get("several") {
        Some(several) => Resolved::Several(browsers_of(several)),
        None => Resolved::NoneConnected,
    }
}
