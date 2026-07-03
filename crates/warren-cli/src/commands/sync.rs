//! `warren sync` — git sync (commit / push / pull / status).

use anyhow::Result;
use warren_core::Engine;

use crate::cli::SyncCmd;

pub(crate) fn sync(eng: &Engine, c: SyncCmd) -> Result<()> {
    match c {
        SyncCmd::Commit { workspace, message } => {
            let committed = eng.commit(&workspace, &message)?;
            println!(
                "{}",
                if committed {
                    "committed"
                } else {
                    "nothing to commit"
                }
            );
        }
        SyncCmd::Push { workspace } => {
            eng.push(&workspace)?;
            println!("pushed");
        }
        SyncCmd::Pull { workspace } => {
            eng.pull(&workspace)?;
            println!("pulled + rebuilt working db");
        }
        SyncCmd::Status { workspace } => {
            print!("{}", eng.sync_status(&workspace)?);
        }
    }
    Ok(())
}
