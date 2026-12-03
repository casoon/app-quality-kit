use crate::commands::common::require_kit_root;
use anyhow::Result;
use aqk_core::skills::list_skills;

pub(crate) fn cmd_list() -> Result<()> {
    let kit_root = require_kit_root()?;
    let skills = list_skills(&kit_root)?;
    println!("Available AQK skills ({}):\n", skills.len());
    for s in skills {
        println!("  {:<32} {}", s.name, s.description);
    }
    Ok(())
}
