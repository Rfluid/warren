//! Shared printing helpers for the CLI.

/// Print a one-line pagination footer when the page doesn't cover the full set.
pub(crate) fn print_page_footer(shown: usize, total: i64, offset: i64) {
    let shown = shown as i64;
    if shown == 0 {
        return;
    }
    let from = offset + 1;
    let to = offset + shown;
    if from > 1 || to < total {
        let next = offset + shown;
        let hint = if to < total {
            format!(" — next: --offset {next}")
        } else {
            String::new()
        };
        println!("[{from}-{to} of {total}]{hint}");
    }
}
