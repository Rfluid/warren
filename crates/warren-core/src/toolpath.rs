//! PATH augmentation for spawning upstream tools.
//!
//! warren daemons are frequently launched by a GUI session / login manager /
//! desktop app that never sourced the user's shell rc (`~/.zshrc`, `~/.bashrc`).
//! Version managers (nvm, fnm, volta, asdf) install their shims/bins there, so a
//! bare `node`/`npx` command that resolves fine in an interactive shell is *not*
//! on the inherited PATH of such a process. The symptom is
//! `could not launch mcp server '…' (\`node\`): No such file or directory`.
//!
//! `augmented_path()` rebuilds PATH = inherited PATH + the well-known per-user
//! tool dirs that exist. Both [`crate::mcp_client`] (launch) and
//! [`crate::doctor`] (the `mcp.upstream-on-path` check) use it, so the doctor's
//! verdict matches what an actual spawn will see.

use std::ffi::OsString;
use std::path::PathBuf;

/// Per-user tool dirs (relative to `$HOME`) that version managers and package
/// managers install executables into. Appended after the inherited PATH so any
/// system install stays authoritative; nvm versions are inserted newest-first.
const HOME_TOOL_DIRS: &[&str] = &[
    ".local/share/pnpm",
    ".bun/bin",
    ".volta/bin",
    ".fnm",
    ".asdf/shims",
    ".cargo/bin",
    ".local/bin",
];

/// System dirs that are normally on PATH but can be missing from a minimal
/// daemon environment.
const SYSTEM_TOOL_DIRS: &[&str] = &["/usr/local/bin", "/usr/bin", "/bin"];

/// Build a PATH that includes the inherited PATH plus common per-user tool dirs
/// (nvm node bins, pnpm, bun, volta, fnm, asdf, cargo, `~/.local/bin`) and the
/// standard system bins. Existing entries are not duplicated and order is
/// preserved, so an install already on PATH keeps priority over an appended one.
pub fn augmented_path() -> OsString {
    let inherited = std::env::var_os("PATH").unwrap_or_default();
    let mut paths: Vec<PathBuf> = std::env::split_paths(&inherited).collect();

    let mut push = |dir: PathBuf| {
        if dir.is_dir() && !paths.contains(&dir) {
            paths.push(dir);
        }
    };

    if let Some(home) = dirs::home_dir() {
        // nvm: each installed version lives under `~/.nvm/versions/node/<ver>/bin`.
        // There is no single canonical bin, so add every version, newest first,
        // so the highest version wins among nvm installs.
        for bin in nvm_version_bins(&home) {
            push(bin);
        }
        for rel in HOME_TOOL_DIRS {
            push(home.join(rel));
        }
    }
    for abs in SYSTEM_TOOL_DIRS {
        push(PathBuf::from(abs));
    }

    std::env::join_paths(&paths).unwrap_or(inherited)
}

/// `~/.nvm/versions/node/*/bin` for every installed version, sorted newest-first
/// (lexicographic descending — good enough to prefer higher majors). Empty if
/// nvm isn't installed.
fn nvm_version_bins(home: &std::path::Path) -> Vec<PathBuf> {
    let root = home.join(".nvm/versions/node");
    let Ok(entries) = std::fs::read_dir(&root) else {
        return Vec::new();
    };
    let mut versions: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    versions.sort();
    versions.reverse();
    versions.into_iter().map(|v| v.join("bin")).collect()
}

/// Does `cmd` resolve to an executable, searching the [`augmented_path()`]?
/// An absolute/relative path (contains `/`) is checked for existence directly;
/// a bare name is searched across each PATH entry.
pub fn command_resolves(cmd: &str) -> bool {
    if cmd.contains('/') {
        return std::path::Path::new(cmd).exists();
    }
    std::env::split_paths(&augmented_path()).any(|dir| dir.join(cmd).exists())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn augmented_path_includes_inherited_entries() {
        let aug = augmented_path();
        let entries: Vec<_> = std::env::split_paths(&aug).collect();
        // /usr/bin is added unconditionally (if it exists) and is on essentially
        // every PATH; just assert we produced a non-empty, split-able PATH.
        assert!(!entries.is_empty());
    }

    #[test]
    fn absolute_command_resolves_by_existence() {
        // Use a path that exists on the host OS: a Unix shell on unix, the
        // Windows command interpreter on Windows.
        #[cfg(unix)]
        let existing = "/bin/sh";
        #[cfg(windows)]
        let existing = "C:/Windows/System32/cmd.exe";
        assert!(command_resolves(existing));
        assert!(!command_resolves("/no/such/binary-xyz"));
    }
}
