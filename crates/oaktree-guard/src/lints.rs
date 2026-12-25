use crate::Rule;
use crate::toml::{Document, Value};

const REQUIRED: &[(&str, &str, &str)] = &[
    ("rust", "unsafe_code", "forbid"),
    ("clippy", "all", "deny"),
    ("clippy", "unwrap_used", "deny"),
    ("clippy", "dbg_macro", "deny"),
    ("clippy", "todo", "deny"),
    ("clippy", "unimplemented", "deny"),
];

pub(crate) fn scan(text: &str) -> Vec<(Rule, usize, String)> {
    let manifest = Document::read(text);
    let mut found = Vec::new();
    if let Some(at) = manifest.first_under("package") {
        let opts_in = manifest
            .get(&["lints", "workspace"])
            .is_some_and(|entry| entry.value == Value::Word("true".to_string()));
        if !opts_in {
            found.push((
                Rule::CrateLints,
                at,
                "the crate does not use the workspace lints; add [lints] with workspace = true".to_string(),
            ));
        }
    }
    if let Some(workspace) = manifest.first_under("workspace") {
        for (tool, lint, level) in REQUIRED {
            let short = ["workspace", "lints", tool, lint];
            let long = ["workspace", "lints", tool, lint, "level"];
            let entry = manifest.get(&short).or_else(|| manifest.get(&long));
            let holds = entry.is_some_and(|entry| match &entry.value {
                Value::Text(given) => given == level || given == "forbid",
                Value::Word(_) => false,
            });
            if !holds {
                found.push((
                    Rule::WorkspaceLints,
                    entry.map_or(workspace, |entry| entry.at),
                    format!("[workspace.lints.{tool}] must set {lint} = \"{level}\""),
                ));
            }
        }
    }
    found
}
