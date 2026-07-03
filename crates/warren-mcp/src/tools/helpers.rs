//! Shared helpers: the tool-definition constructor, argument parsing, and
//! serialization used by both the per-workspace and global surfaces.

use std::collections::BTreeMap;

use serde_json::{json, Value};
use warren_types::{CustomLaunch, PromptDelivery, TaskState};

pub(crate) fn tool(name: &str, description: &str, input_schema: Value) -> Value {
    json!({"name": name, "description": description, "inputSchema": input_schema})
}

// ---- argument helpers ---------------------------------------------------

pub(crate) fn req_str<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("missing required string arg '{key}'"))
}

pub(crate) fn opt_str<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key).and_then(Value::as_str)
}

pub(crate) fn req_bool(args: &Value, key: &str) -> Result<bool, String> {
    args.get(key)
        .and_then(Value::as_bool)
        .ok_or_else(|| format!("missing required boolean arg '{key}'"))
}

pub(crate) fn i64_or(args: &Value, key: &str, default: i64) -> i64 {
    args.get(key).and_then(Value::as_i64).unwrap_or(default)
}

pub(crate) fn parse_state(s: &str) -> Result<TaskState, String> {
    TaskState::parse(s).ok_or_else(|| format!("bad state '{s}' (open|in_progress|done|dropped)"))
}

/// Parse the `key` arg as a state filter: a JSON array of state strings, or a
/// bare string (back-compat). Missing/empty means "every state".
pub(crate) fn parse_states(args: &Value, key: &str) -> Result<Vec<TaskState>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::String(s)) => Ok(vec![parse_state(s)?]),
        Some(Value::Array(arr)) => arr
            .iter()
            .map(|v| {
                v.as_str()
                    .ok_or_else(|| format!("'{key}' array entries must be strings"))
                    .and_then(parse_state)
            })
            .collect(),
        Some(_) => Err(format!("'{key}' must be a string or array of strings")),
    }
}

/// Parse a Custom agent's prompt-delivery spec: `positional` (default), `stdin`,
/// `env`, or `flag:<flag>` (e.g. `flag:-p`).
pub(crate) fn parse_prompt_delivery(s: &str) -> PromptDelivery {
    let s = s.trim();
    match s.to_ascii_lowercase().as_str() {
        "stdin" => PromptDelivery::Stdin,
        "env" | "env_only" | "envonly" => PromptDelivery::EnvOnly,
        _ if s.to_ascii_lowercase().starts_with("flag") => {
            let flag = s.split_once(':').map(|(_, f)| f.trim()).unwrap_or("-p");
            PromptDelivery::Flag(flag.to_string())
        }
        _ => PromptDelivery::Positional,
    }
}

/// Build the [`CustomLaunch`] config from a Custom agent's tool args.
pub(crate) fn custom_launch(args: &Value) -> CustomLaunch {
    CustomLaunch {
        interactive: args
            .get("interactive")
            .and_then(Value::as_bool)
            .unwrap_or(true),
        prompt: opt_str(args, "prompt")
            .map(parse_prompt_delivery)
            .unwrap_or_default(),
    }
}

pub(crate) fn to_text<T: serde::Serialize>(v: &T) -> String {
    serde_json::to_string_pretty(v).unwrap_or_else(|e| format!("serialize error: {e}"))
}

pub(crate) fn str_vec(args: &Value, key: &str) -> Vec<String> {
    args.get(key)
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

pub(crate) fn str_map(args: &Value, key: &str) -> BTreeMap<String, String> {
    args.get(key)
        .and_then(Value::as_object)
        .map(|o| {
            o.iter()
                .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
                .collect()
        })
        .unwrap_or_default()
}
