//! Sensors — observe communications. **Pull-only. Never act.** (Invariant #1.)
//!
//! A sensor reads new messages in its bound scope since the stored cursor, and
//! that is *all* it can do — the trait deliberately exposes no actuator. The
//! brain turns observed messages into tasks/drafts, which then pass the gate.
//!
//! Real adapters (Discord official API, WhatsApp bridge, Jira) implement
//! [`Sensor`]. V1 ships the trait + cursor plumbing; adapters land per roadmap
//! steps 3 and 6.

use warren_types::{SensorBinding, SensorCursor, SensorKind};

use crate::error::Result;
use crate::store::WorkspaceStore;
use crate::util::now;

/// One observed message in a bound channel/chat.
#[derive(Debug, Clone)]
pub struct Message {
    /// Opaque, monotonically increasing id used as the cursor.
    pub id: String,
    pub author: String,
    pub body: String,
    /// Scope this came from (channel id / chat jid), matching the binding.
    pub scope_key: String,
}

/// A pull-only observer over a bound scope. Implementors hold **no** actuator.
pub trait Sensor {
    fn kind(&self) -> SensorKind;

    /// Fetch messages strictly after `since` (the stored cursor) for `scope_key`.
    fn fetch(&self, scope_key: &str, since: Option<&str>) -> Result<Vec<Message>>;
}

/// Poll a sensor for one binding, advancing the persisted cursor. Returns the
/// new messages so the caller (scheduler/brain) can turn them into tasks/drafts.
pub fn poll(
    store: &WorkspaceStore,
    sensor: &dyn Sensor,
    binding: &SensorBinding,
) -> Result<Vec<Message>> {
    let scope_key = scope_key_of(binding);
    let cursor = store.get_cursor(sensor.kind(), &scope_key)?;
    let since = cursor.as_ref().and_then(|c| c.last_seen.as_deref());
    let msgs = sensor.fetch(&scope_key, since)?;
    if let Some(last) = msgs.last() {
        store.upsert_cursor(&SensorCursor {
            workspace: store.workspace().clone(),
            kind: sensor.kind(),
            scope_key,
            last_seen: Some(last.id.clone()),
            updated_at: now(),
        })?;
    }
    Ok(msgs)
}

/// Derive a stable scope key from a binding's scope (its `scope_key` field, or a
/// JSON-stable fallback) so cursors line up across polls.
pub fn scope_key_of(binding: &SensorBinding) -> String {
    binding
        .scope
        .get("scope_key")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| binding.scope.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::WorkspaceStore;
    use tempfile::tempdir;

    /// A fixture sensor that replays a fixed list — proves cursor advancement
    /// without any network. (Also demonstrates: a sensor *cannot* act.)
    struct FixtureSensor {
        msgs: Vec<Message>,
    }
    impl Sensor for FixtureSensor {
        fn kind(&self) -> SensorKind {
            SensorKind::Discord
        }
        fn fetch(&self, _scope: &str, since: Option<&str>) -> Result<Vec<Message>> {
            let out = match since {
                None => self.msgs.clone(),
                Some(s) => self
                    .msgs
                    .iter()
                    .skip_while(|m| m.id != s)
                    .skip(1)
                    .cloned()
                    .collect(),
            };
            Ok(out)
        }
    }

    #[test]
    fn cursor_advances_across_polls() {
        let dir = tempdir().unwrap();
        let store = WorkspaceStore::open(&"w".to_string(), dir.path()).unwrap();
        let binding = SensorBinding {
            kind: SensorKind::Discord,
            scope: serde_json::json!({"scope_key": "general"}),
        };
        let sensor = FixtureSensor {
            msgs: vec![
                Message {
                    id: "1".into(),
                    author: "a".into(),
                    body: "hi".into(),
                    scope_key: "general".into(),
                },
                Message {
                    id: "2".into(),
                    author: "b".into(),
                    body: "yo".into(),
                    scope_key: "general".into(),
                },
            ],
        };
        let first = poll(&store, &sensor, &binding).unwrap();
        assert_eq!(first.len(), 2);
        // Second poll sees nothing new (cursor at "2").
        let second = poll(&store, &sensor, &binding).unwrap();
        assert_eq!(second.len(), 0);
    }
}
