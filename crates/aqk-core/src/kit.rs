//! The kit content (skills, schemas, workflows, scenarios) embedded into the binary.
//!
//! A kit directory on disk (`AQK_HOME`, a checkout above the current directory or the binary)
//! always wins, so changes in a checkout take effect immediately. Without one, the embedded copy
//! is written once to a versioned cache directory and used from there.
//! `adapters/` is not embedded: it is Node code with its own `node_modules`.

use anyhow::{Context, Result};
use include_dir::{Dir, DirEntry, include_dir};
use std::fs;
use std::path::{Path, PathBuf};

static SKILLS: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/../../skills");
static SCHEMAS: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/../../schemas");
static WORKFLOWS: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/../../workflows");
static SCENARIOS: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/../../scenarios");

fn parts() -> [(&'static str, &'static Dir<'static>); 4] {
    [
        ("skills", &SKILLS),
        ("schemas", &SCHEMAS),
        ("workflows", &WORKFLOWS),
        ("scenarios", &SCENARIOS),
    ]
}

/// Disk kit if present, else the embedded kit extracted to the cache directory.
pub fn resolve_kit_root() -> Option<PathBuf> {
    crate::skills::find_kit_root().or_else(|| embedded_kit_root().ok())
}

/// Like [`resolve_kit_root`], but reports why the embedded kit could not be written.
pub fn require_kit_root() -> Result<PathBuf> {
    match crate::skills::find_kit_root() {
        Some(root) => Ok(root),
        None => embedded_kit_root(),
    }
}

fn fnv(hash: &mut u64, bytes: &[u8]) {
    for b in bytes {
        *hash ^= u64::from(*b);
        *hash = hash.wrapping_mul(0x100000001b3);
    }
}

/// Skill evals are for working on the kit, not for installed copies or the cache.
fn is_evals(entry: &DirEntry<'_>) -> bool {
    matches!(entry, DirEntry::Dir(_)) && entry.path().file_name().is_some_and(|n| n == "evals")
}

fn hash_dir(dir: &Dir<'_>, hash: &mut u64) {
    for entry in dir.entries().iter().filter(|e| !is_evals(e)) {
        fnv(hash, entry.path().to_string_lossy().as_bytes());
        match entry {
            DirEntry::Dir(d) => hash_dir(d, hash),
            DirEntry::File(f) => fnv(hash, f.contents()),
        }
    }
}

fn content_hash() -> u64 {
    let mut hash = 0xcbf29ce484222325;
    for (name, dir) in parts() {
        fnv(&mut hash, name.as_bytes());
        hash_dir(dir, &mut hash);
    }
    hash
}

fn cache_base() -> PathBuf {
    let env_dir = |k: &str| {
        std::env::var_os(k)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    env_dir("XDG_CACHE_HOME")
        .or_else(|| env_dir("LOCALAPPDATA"))
        .or_else(|| env_dir("HOME").map(|h| h.join(".cache")))
        .or_else(|| env_dir("USERPROFILE").map(|h| h.join(".cache")))
        .unwrap_or_else(std::env::temp_dir)
        .join("aqk")
}

/// Extracts the embedded kit (once per version and content) and returns its root.
pub fn embedded_kit_root() -> Result<PathBuf> {
    let base = cache_base();
    let name = format!("kit-{}-{:016x}", env!("CARGO_PKG_VERSION"), content_hash());
    let root = base.join(&name);
    if root.join(".complete").is_file() {
        return Ok(root);
    }
    fs::create_dir_all(&base)
        .with_context(|| format!("Could not create cache directory {}", base.display()))?;
    // Extract next to the target and rename, so parallel runs never see a half-written kit.
    let tmp = base.join(format!("{name}.tmp-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    for (part, dir) in parts() {
        extract(dir, &tmp.join(part))?;
    }
    fs::write(tmp.join(".complete"), b"")?;
    if fs::rename(&tmp, &root).is_err() {
        // Another process finished first.
        let _ = fs::remove_dir_all(&tmp);
        if !root.join(".complete").is_file() {
            anyhow::bail!("Could not write the embedded AQK kit to {}", root.display());
        }
    }
    Ok(root)
}

fn extract(dir: &Dir<'_>, dest: &Path) -> Result<()> {
    fs::create_dir_all(dest)?;
    for entry in dir.entries().iter().filter(|e| !is_evals(e)) {
        let name = entry
            .path()
            .file_name()
            .context("embedded entry without name")?;
        let target = dest.join(name);
        match entry {
            DirEntry::Dir(d) => extract(d, &target)?,
            DirEntry::File(f) => fs::write(&target, f.contents())?,
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_parts_are_not_empty() {
        for (name, dir) in parts() {
            assert!(!dir.entries().is_empty(), "{name} is empty");
        }
        assert!(SKILLS.dirs().count() >= 19);
    }

    #[test]
    fn evals_are_not_extracted() {
        let tmp = tempfile::tempdir().unwrap();
        extract(&SKILLS, tmp.path()).unwrap();
        assert!(tmp.path().join("aqk-usability-review/SKILL.md").is_file());
        assert!(!tmp.path().join("aqk-usability-review/evals").exists());
    }
}
