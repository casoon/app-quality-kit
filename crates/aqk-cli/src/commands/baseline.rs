use anyhow::Result;
use aqk_core::runs::load_run;
use std::path::Path;

pub(crate) fn cmd_accept(cwd: &Path, run_id: &str, assertion: Option<String>) -> Result<()> {
    let (_, run) = load_run(cwd, run_id)?;
    for line in aqk_core::visual::accept_baselines(cwd, &run, assertion.as_deref())? {
        println!("{line}");
    }
    println!("Review the baselines and commit them.");
    Ok(())
}
