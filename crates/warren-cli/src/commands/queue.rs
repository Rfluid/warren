//! `warren queue` — the approval queue (the safety gate).

use anyhow::Result;
use warren_core::approval::{Proposal, Proposed};
use warren_core::Engine;

use crate::cli::QueueCmd;
use crate::output::print_page_footer;

pub(crate) fn queue(eng: &Engine, c: QueueCmd) -> Result<()> {
    match c {
        QueueCmd::List {
            workspace,
            all,
            limit,
            offset,
        } => {
            let (items, total) = eng.list_approvals_page(&workspace, !all, limit, offset)?;
            if items.is_empty() {
                println!("queue empty");
            }
            for a in &items {
                println!(
                    "{:<14} {:<16} {:<10} {}",
                    a.id,
                    a.actuator,
                    format!("{:?}", a.state),
                    a.draft.as_deref().unwrap_or("")
                );
            }
            print_page_footer(items.len(), total, offset);
        }
        QueueCmd::Show { workspace, id } => {
            let items = eng.list_approvals(&workspace, false)?;
            let a = items
                .into_iter()
                .find(|a| a.id == id)
                .ok_or_else(|| anyhow::anyhow!("approval not found: {id}"))?;
            println!("{}", serde_json::to_string_pretty(&a)?);
        }
        QueueCmd::Propose {
            workspace,
            actuator,
            payload,
            draft,
            reason,
        } => {
            let payload: serde_json::Value = serde_json::from_str(&payload)?;
            let mut p = Proposal::new(actuator, payload);
            if let Some(d) = draft {
                p = p.draft(d);
            }
            if let Some(r) = reason {
                p = p.reason(r);
            }
            p = p.source("cli");
            match eng.propose(&workspace, p)? {
                Proposed::Executed { request, result } => {
                    println!("auto-fired {} → {}", request.actuator, result);
                }
                Proposed::Pending(r) => {
                    println!(
                        "queued {} as {} — approve with `warren queue approve {} {}`",
                        r.actuator, r.id, workspace, r.id
                    );
                }
                Proposed::Forbidden(r) => {
                    println!("forbidden by policy: {}", r.actuator);
                }
            }
        }
        QueueCmd::Edit {
            workspace,
            id,
            draft,
            payload,
            reason,
        } => {
            let payload = payload
                .map(|p| serde_json::from_str(&p))
                .transpose()
                .map_err(|e| anyhow::anyhow!("invalid --payload JSON: {e}"))?;
            let a = eng.edit_approval(&workspace, &id, draft, payload, reason)?;
            println!("edited {} (still {:?})", a.id, a.state);
        }
        QueueCmd::Approve {
            workspace,
            id,
            draft,
        } => {
            let result = eng.approve(&workspace, &id, draft)?;
            println!("approved {id} → {result}");
        }
        QueueCmd::Reject {
            workspace,
            id,
            feedback,
        } => {
            eng.reject(&workspace, &id, feedback)?;
            println!("rejected {id}");
        }
    }
    Ok(())
}
