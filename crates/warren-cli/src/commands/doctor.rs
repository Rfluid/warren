//! `warren doctor` — workspace health checks + fixes (F12).

use anyhow::Result;
use warren_core::Engine;

use crate::cli::DoctorCmd;

pub(crate) fn doctor(eng: &Engine, c: DoctorCmd) -> Result<()> {
    match c {
        DoctorCmd::Check { workspace } => {
            let report = eng.doctor(&workspace)?;
            let (mut warns, mut fails) = (0, 0);
            for c in &report.checks {
                let mark = match c.status {
                    warren_types::CheckStatus::Ok => "✔",
                    warren_types::CheckStatus::Warn => {
                        warns += 1;
                        "⚠"
                    }
                    warren_types::CheckStatus::Fail => {
                        fails += 1;
                        "✖"
                    }
                };
                let tag = match &c.fix {
                    warren_types::Fix::Deterministic => "  [fix]",
                    warren_types::Fix::AgentPrompt(_) => "  [agent]",
                    warren_types::Fix::None => "",
                };
                println!("{mark} {:<34} {}{tag}", c.id, c.detail);
                if let warren_types::Fix::AgentPrompt(p) = &c.fix {
                    println!("    prompt: {p}");
                }
            }
            println!("\n{fails} error(s), {warns} warning(s)");
            if report.has_failures() {
                anyhow::bail!("workspace has failing checks");
            }
        }
        DoctorCmd::Fix { workspace, check } => {
            let msg = eng.doctor_fix(&workspace, &check)?;
            println!("{msg}");
        }
    }
    Ok(())
}
