use anyhow::Context;
use anyhow::Result;
use aqk_core::kit::require_kit_root as embedded_or_disk_root;
use std::path::{Path, PathBuf};

/// Shows paths inside the project relative to it, so output stays short and shareable.
pub(crate) fn relative<'a>(path: &'a Path, cwd: &Path) -> &'a Path {
    path.strip_prefix(cwd).unwrap_or(path)
}

pub(crate) fn require_kit_root() -> Result<PathBuf> {
    embedded_or_disk_root().context("Could not locate or extract the AQK kit. Set AQK_HOME.")
}

/// Tells the user, without showing any value, that text was masked before it was stored.
pub(crate) fn report_masked() {
    let n = aqk_core::redact::take_masked_count();
    if n > 0 {
        let s = if n == 1 { "" } else { "s" };
        eprintln!("Note: masked {n} value{s} that looked like a secret or e-mail address.");
    }
}
