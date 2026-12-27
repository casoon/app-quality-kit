//! The kit content (skills, schemas, workflows, scenarios) embedded into the binary.
//!
//! A kit directory on disk (`AQK_HOME`, a checkout above the current directory or the binary)
//! always wins, so changes in a checkout take effect immediately. Without one, the embedded copy
//! is written once to a versioned cache directory and used from there.
//! The Playwright, WebdriverIO and HyperFrames adapter scripts are embedded as an explicit file list (not a
//! directory), so a local `node_modules` is never compiled in. Their npm dependencies are not
//! bundled: `aqk doctor` tells where the adapters resolve from and which `npm install` to run.

use anyhow::{Context, Result};
use include_dir::{Dir, DirEntry, include_dir};
use std::fs;
use std::path::{Path, PathBuf};

static SKILLS: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/../../skills");
static SCHEMAS: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/../../schemas");
static WORKFLOWS: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/../../workflows");
static SCENARIOS: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/../../scenarios");

/// Adapter scripts embedded under `adapters/<driver>/`; tests, fixtures and lockfiles are left out.
/// `embedded_adapters_match_the_checkout` fails when this list and `adapters/` drift apart.
const ADAPTER_FILES: &[(&str, &[u8])] = &[
    (
        "hyperframes/package.json",
        include_bytes!("../../../adapters/hyperframes/package.json"),
    ),
    (
        "hyperframes/render-tutorial.mjs",
        include_bytes!("../../../adapters/hyperframes/render-tutorial.mjs"),
    ),
    (
        "playwright/helpers.mjs",
        include_bytes!("../../../adapters/playwright/helpers.mjs"),
    ),
    (
        "playwright/package.json",
        include_bytes!("../../../adapters/playwright/package.json"),
    ),
    (
        "playwright/playwright.config.ts",
        include_bytes!("../../../adapters/playwright/playwright.config.ts"),
    ),
    (
        "playwright/run-scenario.mjs",
        include_bytes!("../../../adapters/playwright/run-scenario.mjs"),
    ),
    (
        "playwright/motion-audit.mjs",
        include_bytes!("../../../adapters/playwright/motion-audit.mjs"),
    ),
    (
        "playwright/motion-metrics.mjs",
        include_bytes!("../../../adapters/playwright/motion-metrics.mjs"),
    ),
    (
        "playwright/motion-runner.mjs",
        include_bytes!("../../../adapters/playwright/motion-runner.mjs"),
    ),
    (
        "playwright/navigation-guard.mjs",
        include_bytes!("../../../adapters/playwright/navigation-guard.mjs"),
    ),
    (
        "playwright/step-cache.mjs",
        include_bytes!("../../../adapters/playwright/step-cache.mjs"),
    ),
    (
        "webdriverio/lib.mjs",
        include_bytes!("../../../adapters/webdriverio/lib.mjs"),
    ),
    (
        "webdriverio/package.json",
        include_bytes!("../../../adapters/webdriverio/package.json"),
    ),
    (
        "webdriverio/record.mjs",
        include_bytes!("../../../adapters/webdriverio/record.mjs"),
    ),
    (
        "webdriverio/restart.mjs",
        include_bytes!("../../../adapters/webdriverio/restart.mjs"),
    ),
    (
        "webdriverio/run-scenario.mjs",
        include_bytes!("../../../adapters/webdriverio/run-scenario.mjs"),
    ),
    (
        "webdriverio/specs/aqk-scenario.spec.mjs",
        include_bytes!("../../../adapters/webdriverio/specs/aqk-scenario.spec.mjs"),
    ),
    (
        "webdriverio/step-cache.mjs",
        include_bytes!("../../../adapters/webdriverio/step-cache.mjs"),
    ),
    (
        "webdriverio/wdio.conf.mjs",
        include_bytes!("../../../adapters/webdriverio/wdio.conf.mjs"),
    ),
];

/// Where an adapter directory was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdapterSource {
    /// A kit directory on disk (`AQK_HOME` or a checkout).
    Kit,
    /// The copy embedded in the binary, extracted to the cache directory.
    Embedded,
}

impl AdapterSource {
    pub fn describe(self) -> &'static str {
        match self {
            Self::Kit => "kit directory (AQK_HOME or checkout)",
            Self::Embedded => "copy embedded in the aqk binary",
        }
    }
}

/// Resolves `adapters/<adapter>`: the kit directory wins when it has the adapter, otherwise the
/// embedded copy is extracted (once) and used.
pub fn resolve_adapter_dir(
    kit_root: Option<&Path>,
    adapter: &str,
) -> Result<(PathBuf, AdapterSource)> {
    resolve_adapter_dir_with(kit_root, adapter, &embedded_kit_root)
}

fn resolve_adapter_dir_with(
    kit_root: Option<&Path>,
    adapter: &str,
    embedded: &dyn Fn() -> Result<PathBuf>,
) -> Result<(PathBuf, AdapterSource)> {
    let has_adapter = |dir: &Path| dir.join("package.json").is_file();
    if let Some(dir) = kit_root.map(|k| k.join("adapters").join(adapter))
        && has_adapter(&dir)
    {
        return Ok((dir, AdapterSource::Kit));
    }
    let dir = embedded()?.join("adapters").join(adapter);
    if has_adapter(&dir) {
        Ok((dir, AdapterSource::Embedded))
    } else {
        anyhow::bail!("No adapter named '{adapter}' in the AQK kit")
    }
}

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
    for (path, contents) in ADAPTER_FILES {
        fnv(&mut hash, path.as_bytes());
        fnv(&mut hash, contents);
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
    embedded_kit_root_in(&cache_base())
}

fn embedded_kit_root_in(base: &Path) -> Result<PathBuf> {
    let name = format!("kit-{}-{:016x}", env!("CARGO_PKG_VERSION"), content_hash());
    let root = base.join(&name);
    if root.join(".complete").is_file() {
        return Ok(root);
    }
    fs::create_dir_all(base)
        .with_context(|| format!("Could not create cache directory {}", base.display()))?;
    // Extract next to the target and rename, so parallel runs never see a half-written kit.
    let tmp = base.join(format!("{name}.tmp-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    for (part, dir) in parts() {
        extract(dir, &tmp.join(part))?;
    }
    for (path, contents) in ADAPTER_FILES {
        let target = tmp.join("adapters").join(path);
        fs::create_dir_all(target.parent().context("adapter path without parent")?)?;
        fs::write(&target, contents)?;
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
    fn embedded_adapters_match_the_checkout() {
        fn walk(dir: &Path, base: &Path, out: &mut Vec<String>) {
            for entry in fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                let name = path.file_name().unwrap().to_string_lossy().into_owned();
                if path.is_dir() {
                    if !matches!(name.as_str(), "node_modules" | "test" | "fixtures") {
                        walk(&path, base, out);
                    }
                } else if !name.ends_with(".test.mjs")
                    && !name.ends_with(".md")
                    && (name == "package.json" || !name.ends_with(".json"))
                {
                    out.push(
                        path.strip_prefix(base)
                            .unwrap()
                            .to_string_lossy()
                            .replace('\\', "/"),
                    );
                }
            }
        }
        let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../adapters");
        let mut on_disk = Vec::new();
        for adapter in ["hyperframes", "playwright", "webdriverio"] {
            walk(&base.join(adapter), &base, &mut on_disk);
        }
        on_disk.sort();
        let mut embedded: Vec<String> = ADAPTER_FILES.iter().map(|(p, _)| p.to_string()).collect();
        embedded.sort();
        assert_eq!(on_disk, embedded);
    }

    #[test]
    fn embedded_kit_contains_the_adapters() {
        let base = tempfile::tempdir().unwrap();
        let root = embedded_kit_root_in(base.path()).unwrap();
        for adapter in ["playwright", "webdriverio"] {
            let dir = root.join("adapters").join(adapter);
            assert!(dir.join("run-scenario.mjs").is_file());
            assert!(dir.join("package.json").is_file());
        }
        let hyperframes = root.join("adapters/hyperframes");
        assert!(hyperframes.join("render-tutorial.mjs").is_file());
        assert!(hyperframes.join("package.json").is_file());
    }

    #[test]
    fn kit_dir_wins_over_embedded_adapters() {
        let kit = tempfile::tempdir().unwrap();
        let dir = kit.path().join("adapters/playwright");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("package.json"), "{}").unwrap();
        let cache = tempfile::tempdir().unwrap();
        let embedded = || embedded_kit_root_in(cache.path());
        let (found, source) =
            resolve_adapter_dir_with(Some(kit.path()), "playwright", &embedded).unwrap();
        assert_eq!((found, source), (dir, AdapterSource::Kit));
        // Nothing was extracted when the kit directory had the adapter.
        assert_eq!(fs::read_dir(cache.path()).unwrap().count(), 0);
    }

    #[test]
    fn embedded_adapters_are_used_without_a_kit_dir() {
        let cache = tempfile::tempdir().unwrap();
        let embedded = || embedded_kit_root_in(cache.path());
        for kit in [None, Some(tempfile::tempdir().unwrap())] {
            let (found, source) =
                resolve_adapter_dir_with(kit.as_ref().map(|k| k.path()), "webdriverio", &embedded)
                    .unwrap();
            assert_eq!(source, AdapterSource::Embedded);
            assert!(found.starts_with(cache.path()));
            assert!(found.join("run-scenario.mjs").is_file());
        }
        assert!(resolve_adapter_dir_with(None, "nope", &embedded).is_err());
    }

    #[test]
    fn evals_are_not_extracted() {
        let tmp = tempfile::tempdir().unwrap();
        extract(&SKILLS, tmp.path()).unwrap();
        assert!(tmp.path().join("aqk-usability-review/SKILL.md").is_file());
        assert!(!tmp.path().join("aqk-usability-review/evals").exists());
    }
}
