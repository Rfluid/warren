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
