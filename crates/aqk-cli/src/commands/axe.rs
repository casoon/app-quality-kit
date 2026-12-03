use crate::commands::common::report_masked;
use anyhow::Context;
use anyhow::Result;
use std::path::Path;

pub(crate) fn cmd_axe_serve(cwd: &Path, run_id: &str, check_id: &str, port: u16) -> Result<()> {
    use std::io::Write;
    let mut recorder = aqk_core::axe::AxeRecorder::new(cwd, run_id, check_id)?;
    let listener = std::net::TcpListener::bind(("127.0.0.1", port))
        .with_context(|| format!("Could not listen on 127.0.0.1:{port}; pick another --port."))?;
    let port = listener.local_addr()?.port();
    println!(
        "axe-core {} on http://127.0.0.1:{port} for run {run_id}, check {check_id} (Ctrl-C to stop)",
        aqk_core::axe::AXE_VERSION
    );
    println!(
        "Run in the page (e.g. javascript_exec):\n{}",
        aqk_core::axe::page_snippet(port)
    );
    std::io::stdout().flush()?;
    aqk_core::axe::serve(listener, &mut recorder, None, |line| {
        println!("{line}");
        let _ = std::io::stdout().flush();
        report_masked();
    })
}
