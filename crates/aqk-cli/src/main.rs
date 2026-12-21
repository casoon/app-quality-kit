mod cli;
mod commands;

use anyhow::Result;
use clap::Parser;
use cli::*;
use commands::*;

fn main() -> Result<()> {
    let result = run_cli();
    commands::common::report_masked();
    result
}

fn run_cli() -> Result<()> {
    let cli = Cli::parse();
    let cwd = std::env::current_dir()?;

    match cli.command {
        None => menu::run_interactive_menu(&cwd),
        Some(Commands::Init {
            name,
            framework,
            start,
        }) => init::cmd_init(&cwd, name, framework, start),
        Some(Commands::Doctor { fix }) => doctor::cmd_doctor(&cwd, fix),
        Some(Commands::Eval { action }) => match action {
            EvalAction::List => eval::cmd_list(),
            EvalAction::Grade { case, run_json } => eval::cmd_grade(&case, &run_json),
            EvalAction::Summary { dir, format } => eval::cmd_summary(&cwd, dir.as_deref(), format),
        },
        Some(Commands::Baseline {
            action: BaselineAction::Accept { run_id, assertion },
        }) => baseline::cmd_accept(&cwd, &run_id, assertion),
        Some(Commands::Axe {
            action: AxeAction::Serve { run, check, port },
        }) => axe::cmd_axe_serve(&cwd, &run, &check, port),
        Some(Commands::Install { agent, global }) => install::cmd_install(&cwd, agent, global),
        Some(Commands::Skills { action }) => match action {
            SkillsAction::List => skills::cmd_list(),
        },
        Some(Commands::Review {
            skill,
            manual,
            agent,
        }) => review::cmd_review(&cwd, &skill, manual, agent),
        Some(Commands::Scenario { action }) => match action {
            ScenarioAction::Run {
                scenario,
                guided,
                automated,
                driver,
                dry_run,
                record,
            } => scenario::cmd_run(&cwd, scenario, guided, automated, driver, dry_run, record),
            ScenarioAction::Extract {
                run_id,
                name,
                out,
                force,
            } => scenario::cmd_extract(&cwd, &run_id, name.as_deref(), out, force),
            ScenarioAction::Cache { action } => scenario::cmd_cache(&cwd, action),
        },
        Some(Commands::Workflow { action }) => workflow::cmd_workflow(&cwd, action),
        Some(Commands::Video { action }) => match action {
            VideoAction::Create {
                scenario,
                recording,
            } => video::cmd_create(&cwd, scenario, recording),
        },
        Some(Commands::Knowledge { target }) => knowledge::cmd_knowledge(&cwd, target.as_deref()),
        Some(Commands::Run { action }) => run::cmd_run(&cwd, action),
        Some(Commands::Report {
            run_id,
            format,
            compare,
            trend,
            last,
            workflow,
            scenario,
            action,
        }) => match action {
            Some(ReportAction::Latest { format, compare }) => {
                report::cmd_report(&cwd, None, format, compare)
            }
            None if trend => report::cmd_trend(
                &cwd,
                format,
                last.unwrap_or(10) as usize,
                workflow.as_deref(),
                scenario.as_deref(),
            ),
            None => report::cmd_report(&cwd, run_id.as_deref(), format, compare),
        },
        Some(Commands::Release { action }) => match action {
            ReleaseAction::Check {
                require_all_checked,
                run,
            } => release::cmd_check(&cwd, require_all_checked, run),
        },
        Some(Commands::Issues { action }) => match action {
            IssuesAction::Export { repo, approve } => issues::cmd_export(&cwd, repo, approve),
        },
    }
}
