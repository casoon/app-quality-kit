use crate::cli::*;
use crate::commands::common::require_kit_root;
use anyhow::Result;
use aqk_core::skills::{AgentTarget, InstallScope, install_skills_scoped, resolve_install_dir};
use std::path::Path;

pub(crate) fn cmd_install(cwd: &Path, agent: AgentArg, global: bool) -> Result<()> {
    let kit_root = require_kit_root()?;
    let target = match agent {
        AgentArg::Codex => AgentTarget::Codex,
        AgentArg::Claude => AgentTarget::Claude,
        AgentArg::Cursor => AgentTarget::Cursor,
        AgentArg::Gemini => AgentTarget::Gemini,
        AgentArg::Agents => AgentTarget::Agents,
    };
    let scope = if global {
        InstallScope::Global
    } else {
        InstallScope::Project
    };
    let dest = resolve_install_dir(cwd, target, scope)?;
    let installed = install_skills_scoped(&kit_root, cwd, target, scope)?;
    println!(
        "Installed {} AQK skills into {}",
        installed.len(),
        dest.display()
    );
    Ok(())
}
