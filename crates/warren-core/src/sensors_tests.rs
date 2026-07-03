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
