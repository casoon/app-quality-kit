use anyhow::{Context, Result, bail};
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

#[derive(Debug, Clone)]
pub struct SkillInfo {
    pub name: String,
    pub short_name: String,
    pub description: String,
    pub path: PathBuf,
}

#[derive(Debug, Clone)]
pub struct ChecklistItem {
    pub id: String,
    pub title: String,
    /// Marked `` `real-backend` `` after the id: a mock backend cannot prove this item.
    pub needs_real_backend: bool,
}

/// Marker after the item id for checks a mock backend cannot prove.
pub const REAL_BACKEND_TAG: &str = "`real-backend`";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentTarget {
    Codex,
    Claude,
    Cursor,
    Gemini,
    /// Generic `.agents/skills` location read by several agents (same directory as `Codex`).
    Agents,
}

impl AgentTarget {
    pub fn relative_dir(&self) -> &'static str {
        match self {
            Self::Codex | Self::Agents => ".agents/skills",
            Self::Claude => ".claude/skills",
            Self::Cursor => ".cursor/skills",
            Self::Gemini => ".gemini/skills",
        }
    }
}

/// Kit directory on disk (`AQK_HOME`, checkout above cwd or binary). `AQK_EMBEDDED_ONLY=1`
/// turns the lookup off so only the embedded kit is used (see `kit::resolve_kit_root`).
pub fn find_kit_root() -> Option<PathBuf> {
    if std::env::var("AQK_EMBEDDED_ONLY").is_ok_and(|v| v == "1") {
        return None;
    }
    if let Ok(env_root) = std::env::var("AQK_HOME") {
        let p = PathBuf::from(env_root);
        if p.join("skills").is_dir() {
            return Some(p);
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        for ancestor in cwd.ancestors() {
            if ancestor.join("skills").is_dir() && ancestor.join("schemas").is_dir() {
                return Some(ancestor.to_path_buf());
            }
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        for ancestor in exe.ancestors() {
            if ancestor.join("skills").is_dir() && ancestor.join("schemas").is_dir() {
                return Some(ancestor.to_path_buf());
            }
        }
    }
    None
}

pub fn list_skills(kit_root: &Path) -> Result<Vec<SkillInfo>> {
    let skills_dir = kit_root.join("skills");
    if !skills_dir.is_dir() {
        bail!("Skills directory not found at {}", skills_dir.display());
    }
    let mut skills = Vec::new();
    for entry in fs::read_dir(&skills_dir)? {
        let entry = entry?;
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let skill_md = path.join("SKILL.md");
        if !skill_md.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        let description = parse_frontmatter_description(&skill_md).unwrap_or_default();
        let short_name = name.strip_prefix("aqk-").unwrap_or(&name).to_string();
        skills.push(SkillInfo {
            name,
            short_name,
            description,
            path,
        });
    }
    skills.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(skills)
}

pub fn resolve_skill(kit_root: &Path, query: &str) -> Result<SkillInfo> {
    let skills = list_skills(kit_root)?;
    let normalized = query.trim().to_lowercase();

    // Direct match on full name or short name
    if let Some(s) = skills
        .iter()
        .find(|s| s.name == normalized || s.short_name == normalized)
    {
        return Ok(s.clone());
    }

    // Common CLI shorthands (e.g., "usability" -> "aqk-usability-review")
    let aliases: &[(&str, &str)] = &[
        ("usability", "aqk-usability-review"),
        ("discovery", "aqk-app-discovery"),
        ("visual", "aqk-visual-ui-audit"),
        ("accessibility", "aqk-accessibility-audit"),
        ("a11y", "aqk-accessibility-audit"),
        ("keyboard", "aqk-keyboard-navigation"),
        ("edge-case", "aqk-edge-case-testing"),
        ("cross-platform", "aqk-cross-platform-testing"),
        ("performance", "aqk-performance-review"),
        ("motion", "aqk-motion-rendering-audit"),
        ("regression", "aqk-regression-testing"),
        ("release", "aqk-release-validation"),
        ("video", "aqk-tutorial-video"),
        ("docs", "aqk-documentation-generation"),
        ("publishing", "aqk-video-publishing"),
    ];
    if let Some((_, target)) = aliases.iter().find(|(alias, _)| *alias == normalized)
        && let Some(s) = skills.iter().find(|s| s.name == *target)
    {
        return Ok(s.clone());
    }

    // Prefix match on short name
    if let Some(s) = skills
        .iter()
        .find(|s| s.short_name.starts_with(&normalized))
    {
        return Ok(s.clone());
    }

    bail!(
        "Skill '{}' not found. Run `aqk skills list` to see available skills.",
        query
    );
}

pub fn parse_checklist(checklist_path: &Path) -> Result<Vec<ChecklistItem>> {
    let content = fs::read_to_string(checklist_path)
        .with_context(|| format!("Failed to read checklist at {}", checklist_path.display()))?;
    let mut items = Vec::new();
    for line in content.lines() {
        let trimmed = line.trim();
        let rest = if let Some(r) = trimmed.strip_prefix("- [ ] ") {
            r
        } else if let Some(r) = trimmed.strip_prefix("- [x] ") {
            r
        } else {
            continue;
        };
        if let Some(after_tick) = rest.strip_prefix('`')
            && let Some((id, title)) = after_tick.split_once('`')
        {
            let title = title.trim();
            let (needs_real_backend, title) = match title.strip_prefix(REAL_BACKEND_TAG) {
                Some(rest) => (true, rest.trim()),
                None => (false, title),
            };
            items.push(ChecklistItem {
                id: id.trim().to_string(),
                title: title.to_string(),
                needs_real_backend,
            });
            continue;
        }
        let idx = items.len() + 1;
        items.push(ChecklistItem {
            id: format!("item-{idx:02}"),
            title: rest.trim().to_string(),
            needs_real_backend: false,
        });
    }
    Ok(items)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallScope {
    Project,
    Global,
}

pub fn resolve_install_dir(
    project_root: &Path,
    target: AgentTarget,
    scope: InstallScope,
) -> Result<PathBuf> {
    match scope {
        InstallScope::Project => Ok(project_root.join(target.relative_dir())),
        InstallScope::Global => {
            let home = std::env::var_os("HOME")
                .or_else(|| std::env::var_os("USERPROFILE"))
                .map(PathBuf::from)
                .context("Could not determine home directory ($HOME / %USERPROFILE%) for --global install")?;
            Ok(home.join(target.relative_dir()))
        }
    }
}

pub fn install_skills(
    kit_root: &Path,
    project_root: &Path,
    target: AgentTarget,
) -> Result<Vec<PathBuf>> {
    install_skills_scoped(kit_root, project_root, target, InstallScope::Project)
}

pub fn install_skills_scoped(
    kit_root: &Path,
    project_root: &Path,
    target: AgentTarget,
    scope: InstallScope,
) -> Result<Vec<PathBuf>> {
    let skills = list_skills(kit_root)?;
    let dest_root = resolve_install_dir(project_root, target, scope)?;
    fs::create_dir_all(&dest_root)?;

    let mut installed = Vec::new();
    for skill in skills {
        let skill_dest = dest_root.join(&skill.name);
        copy_dir_recursive(&skill.path, &skill_dest)?;
        installed.push(skill_dest);
    }
    Ok(installed)
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir_all(dst)?;
    for entry in WalkDir::new(src) {
        let entry = entry?;
        let rel = entry.path().strip_prefix(src)?;
        if rel.as_os_str().is_empty() || rel.starts_with("evals") {
            continue;
        }
        let target = dst.join(rel);
        if entry.file_type().is_dir() {
            fs::create_dir_all(&target)?;
        } else {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

fn parse_frontmatter_description(path: &Path) -> Option<String> {
    let content = fs::read_to_string(path).ok()?;
    let mut in_frontmatter = false;
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed == "---" {
            if in_frontmatter {
                break;
            }
            in_frontmatter = true;
            continue;
        }
        if in_frontmatter && let Some(desc) = trimmed.strip_prefix("description:") {
            return Some(desc.trim().trim_matches('"').to_string());
        }
    }
    None
}
