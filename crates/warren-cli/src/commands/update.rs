//! `warren update` — self-update via the install / uninstall scripts.

use anyhow::Result;

/// Raw `main`-branch URLs of the install/uninstall scripts, used when `warren
/// update` runs outside a source checkout (the two-curl flow from the README).
const UNINSTALL_URL: &str = "https://raw.githubusercontent.com/Rfluid/warren/main/uninstall.sh";
const INSTALL_URL: &str = "https://raw.githubusercontent.com/Rfluid/warren/main/install.sh";

/// `warren update` — re-run the uninstall + install scripts in the current dir.
///
/// In a warren source checkout (cwd has `install.sh`, `uninstall.sh`, and a
/// `Cargo.toml`) this runs the local scripts, mirroring `just update`:
/// `./uninstall.sh` then `./install.sh`, which rebuilds from source. Anywhere
/// else it streams the scripts from GitHub (`curl … | bash`), the README's
/// two-curl flow. Either way, `args` are forwarded to both scripts so a
/// `--components <subset>` selection narrows the uninstall as well as the
/// install; `uninstall.sh` ignores install-only flags (`--mode`/`--branch`/
/// `--version`) it doesn't understand.
pub(crate) fn update(args: Vec<String>) -> Result<()> {
    use std::process::Command as Proc;

    let cwd = std::env::current_dir()?;
    let in_checkout = cwd.join("install.sh").is_file()
        && cwd.join("uninstall.sh").is_file()
        && cwd.join("Cargo.toml").is_file();

    if in_checkout {
        println!(
            "warren update: source checkout detected — running ./uninstall.sh then ./install.sh"
        );
        run(Proc::new("bash")
            .arg("./uninstall.sh")
            .args(&args)
            .current_dir(&cwd))?;
        run(Proc::new("bash")
            .arg("./install.sh")
            .args(&args)
            .current_dir(&cwd))?;
    } else {
        println!("warren update: fetching install scripts from GitHub…");
        curl_bash(UNINSTALL_URL, &args, &cwd)?;
        curl_bash(INSTALL_URL, &args, &cwd)?;
    }
    println!("✔ warren update complete.");
    Ok(())
}

/// Stream a script from `url` into bash, forwarding `args` to it, run in `cwd`.
/// `$0` is the URL and `$@` the forwarded args, so the piped script (install.sh)
/// sees them as its own positional arguments.
fn curl_bash(url: &str, args: &[String], cwd: &std::path::Path) -> Result<()> {
    let mut cmd = std::process::Command::new("bash");
    cmd.arg("-c")
        .arg(r#"curl -fsSL "$0" | bash -s -- "$@""#)
        .arg(url)
        .args(args)
        .current_dir(cwd);
    run(&mut cmd)
}

/// Run a child to completion, mapping a non-zero exit to an error.
fn run(cmd: &mut std::process::Command) -> Result<()> {
    let status = cmd
        .status()
        .map_err(|e| anyhow::anyhow!("failed to run {:?}: {e}", cmd.get_program()))?;
    if !status.success() {
        anyhow::bail!("`{:?}` exited with {status}", cmd.get_program());
    }
    Ok(())
}
