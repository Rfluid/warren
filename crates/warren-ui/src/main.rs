//! Warren desktop UI.
//!
//! The real surface is a **GPUI** (Zed's GPU UI) desktop app — see [`app`] —
//! behind the default `desktop` feature. It is a *thin client*: it holds no
//! state or policy, reading and writing everything through
//! [`warren_core::Engine`] (the same API boundary the CLI uses; see
//! `docs/engineering/architecture.md`).
//!
//! Built with `--no-default-features`, the binary instead renders the
//! [`text_dashboard`] — the no-GPU fallback over the same core API — so a host
//! without a display/GPU/font stack can still inspect a workspace.

#[cfg(feature = "desktop")]
mod app;
#[cfg(not(feature = "desktop"))]
mod text_dashboard;
#[cfg(feature = "desktop")]
mod updater;

fn main() -> anyhow::Result<()> {
    #[cfg(feature = "desktop")]
    {
        app::run()
    }
    #[cfg(not(feature = "desktop"))]
    {
        text_dashboard::run()
    }
}
