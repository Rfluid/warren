//! `warren feed` — read-only briefs (digests) the agent posts.

use anyhow::Result;
use warren_core::Engine;

use crate::cli::FeedCmd;
use crate::output::print_page_footer;

pub(crate) fn feed(eng: &Engine, c: FeedCmd) -> Result<()> {
    match c {
        FeedCmd::Post {
            workspace,
            title,
            body,
            source,
            tags,
        } => {
            let b = eng.create_brief(&workspace, &title, &body, &source, tags)?;
            println!("posted brief {} — {}", b.id, b.title);
        }
        FeedCmd::Edit {
            workspace,
            id,
            title,
            body,
            source,
            tags,
        } => {
            let b = eng.edit_brief(
                &workspace,
                &id,
                title.as_deref(),
                body.as_deref(),
                source.as_deref(),
                tags,
            )?;
            println!("edited brief {} — {}", b.id, b.title);
        }
        FeedCmd::List {
            workspace,
            unread,
            limit,
            offset,
        } => {
            let (briefs, total) = eng.list_briefs_page(&workspace, unread, limit, offset)?;
            if briefs.is_empty() {
                println!("no briefs");
            }
            for b in &briefs {
                let mark = if b.read_at.is_some() { " " } else { "●" };
                let tags = if b.tags.is_empty() {
                    String::new()
                } else {
                    format!(" [{}]", b.tags.join(","))
                };
                println!("{mark} {:<14} {}{tags}", b.id, b.title);
            }
            print_page_footer(briefs.len(), total, offset);
        }
        FeedCmd::Show { workspace, id } => {
            let b = eng.get_brief(&workspace, &id)?;
            println!("{}", serde_json::to_string_pretty(&b)?);
        }
        FeedCmd::Read {
            workspace,
            id,
            unread,
        } => {
            let b = eng.set_brief_read(&workspace, &id, !unread)?;
            println!(
                "brief {} → {}",
                b.id,
                if b.read_at.is_some() {
                    "read"
                } else {
                    "unread"
                }
            );
        }
        FeedCmd::Remove { workspace, id } => {
            eng.delete_brief(&workspace, &id)?;
            println!("deleted brief {id}");
        }
    }
    Ok(())
}
