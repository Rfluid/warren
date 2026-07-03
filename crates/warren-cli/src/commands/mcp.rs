//! `warren mcp` — register + wrap upstream MCP servers.

use std::collections::BTreeMap;

use anyhow::Result;
use warren_core::Engine;
// NOTE: `SensorKind` import commented out with the sensor surface. See
// .agent/audit/tasks/2026/06/2026-06-26-003-comment-out-sensor-surface-cli-mcp-ui-for-now/
use warren_types::{/* SensorKind, */ McpServer, WrapPolicy};

use crate::cli::McpCmd;

// Sensor surface commented out for now — see audit task
// 2026-06-26-003-comment-out-sensor-surface-cli-mcp-ui-for-now.
// fn sensor(eng: &mut Engine, c: SensorCmd) -> Result<()> {
//     match c {
//         SensorCmd::Add {
//             workspace,
//             kind,
//             scope_key,
//         } => {
//             let k = SensorKind::parse(&kind)
//                 .ok_or_else(|| anyhow::anyhow!("unknown sensor kind: {kind}"))?;
//             eng.bind_sensor(&workspace, k, serde_json::json!({ "scope_key": scope_key }))?;
//             println!("bound {kind} sensor scoped to '{scope_key}' on '{workspace}'");
//         }
//         SensorCmd::List { workspace } => {
//             let w = eng.get_workspace(&workspace)?;
//             if w.sensors.is_empty() {
//                 println!("no sensors bound — warren observes nothing here");
//             }
//             for s in &w.sensors {
//                 println!("{:<10} {}", s.kind.as_str(), s.scope);
//             }
//         }
//     }
//     Ok(())
// }

pub(crate) fn mcp(eng: &mut Engine, c: McpCmd) -> Result<()> {
    match c {
        McpCmd::Add {
            workspace,
            id,
            command,
            args,
            env,
        } => {
            let mut envs = BTreeMap::new();
            for kv in env {
                let (k, v) = kv
                    .split_once('=')
                    .ok_or_else(|| anyhow::anyhow!("--env wants KEY=VALUE, got '{kv}'"))?;
                envs.insert(k.to_string(), v.to_string());
            }
            eng.add_mcp_server(
                &workspace,
                McpServer {
                    id: id.clone(),
                    command,
                    args,
                    env: envs,
                    wrap: WrapPolicy::default(),
                    cwd: None,
                },
            )?;
            println!("registered mcp server '{id}' on '{workspace}' (.mcp.json regenerated)");
            println!("next: classify outward tools with `warren mcp wrap {workspace} {id} --approval-tool <tool>`");
        }
        McpCmd::Wrap {
            workspace,
            id,
            approval_tool,
            scope,
        } => {
            let scope = match scope {
                Some(s) => serde_json::from_str(&s)
                    .map_err(|e| anyhow::anyhow!("--scope must be JSON: {e}"))?,
                None => serde_json::Value::Null,
            };
            eng.set_mcp_wrap(
                &workspace,
                &id,
                WrapPolicy {
                    approval_tools: approval_tool,
                    read_tools: warren_types::ReadTools::Rest,
                    scope,
                },
            )?;
            println!("updated wrap policy for '{id}'");
        }
        McpCmd::List { workspace } => {
            let servers = eng.list_mcp_servers(&workspace)?;
            if servers.is_empty() {
                println!("no mcp servers — add one with `warren mcp add`");
            }
            for s in servers {
                println!(
                    "{:<12} cmd={:<20} gated=[{}] scope={}",
                    s.id,
                    s.command,
                    s.wrap.approval_tools.join(","),
                    if s.wrap.scope.is_null() {
                        "none"
                    } else {
                        "set"
                    }
                );
            }
        }
        McpCmd::Remove { workspace, id } => {
            eng.remove_mcp_server(&workspace, &id)?;
            println!("removed mcp server '{id}' (.mcp.json regenerated)");
        }
    }
    Ok(())
}
