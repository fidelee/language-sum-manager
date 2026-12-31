//! Cross-module tests with offline release fixtures.
mod catalog;
mod installation;
mod sources;

use crate::plugins::registry::Target;
use serde_json::{Value, json};

const MAC: Target = Target {
    os: "macos",
    arm: true,
};
const WIN: Target = Target {
    os: "windows",
    arm: false,
};
const LINUX: Target = Target {
    os: "linux",
    arm: false,
};

fn asset(tag: &str, files: &[&str]) -> Value {
    let assets = files
        .iter()
        .map(|n| json!({"name":n,"browser_download_url":format!("https://example.org/{n}")}))
        .collect::<Vec<_>>();
    json!([{"tag_name":tag,"assets":assets}])
}
