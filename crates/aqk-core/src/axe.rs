//! axe-core for agent sessions: `aqk axe serve` hands the bundled `axe.min.js` to a page the
//! agent drives in its own browser or webview and records the result the page posts back.
//!
//! Outcome rule (checklist `a11y-05`): any `critical` or `serious` violation fails the check,
//! otherwise it passes. `incomplete` rules are reported in the note, never counted.

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

use crate::models::CheckOutcome;
use crate::project::{AQK_DIR, save_run};
use crate::redact::{redact, redact_json};
use crate::runs::{load_run, set_check};

pub const AXE_VERSION: &str = "4.14.1";
pub const AXE_JS: &[u8] = include_bytes!("../../../vendor/axe-core/axe.min.js");
/// Same rule set as the Playwright adapter.
pub const AXE_TAGS: [&str; 5] = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"];
const MAX_BODY: usize = 64 * 1024 * 1024;

/// Outcome and note for one axe result (`axe.run()` output).
pub fn evaluate(result: &Value) -> Result<(CheckOutcome, String)> {
    let violations = result
        .get("violations")
        .and_then(Value::as_array)
        .context("Not an axe result: `violations` is missing.")?;
    let url = result.get("url").and_then(Value::as_str).unwrap_or("page");
    let count = |impact: &str| {
        violations
            .iter()
            .filter(|v| v.get("impact").and_then(Value::as_str) == Some(impact))
            .count()
    };
    let (critical, serious) = (count("critical"), count("serious"));
    let rules: Vec<String> = violations
        .iter()
        .map(|v| {
            format!(
                "{} ({})",
                v.get("id").and_then(Value::as_str).unwrap_or("?"),
                v.get("impact").and_then(Value::as_str).unwrap_or("unknown")
            )
        })
        .collect();
    let incomplete = result
        .get("incomplete")
        .and_then(Value::as_array)
        .map_or(0, Vec::len);
    let mut note = if rules.is_empty() {
        format!("{url}: no violations")
    } else {
        format!("{url}: {} violation(s): {}", rules.len(), rules.join(", "))
    };
    if incomplete > 0 {
        note.push_str(&format!("; {incomplete} rule(s) need manual review"));
    }
    let outcome = if critical + serious > 0 {
        CheckOutcome::Failed
    } else {
        CheckOutcome::Passed
    };
    Ok((outcome, note))
}

/// JavaScript an agent runs in the page (e.g. via `javascript_exec`): loads axe from the
/// server, scans the document and posts the result back. Evaluates to the recorded outcome.
pub fn page_snippet(port: u16) -> String {
    let base = format!("http://127.0.0.1:{port}");
    let tags = AXE_TAGS.map(|t| format!("'{t}'")).join(", ");
    format!(
        "await new Promise((ok, err) => {{ if (window.axe) return ok(); const s = document.createElement('script'); \
s.src = '{base}/axe.min.js'; s.onload = ok; s.onerror = () => err(new Error('axe could not be loaded (CSP?)')); \
document.head.appendChild(s); }}); \
const r = await axe.run(document, {{ runOnly: {{ type: 'tag', values: [{tags}] }} }}); \
await fetch('{base}/result', {{ method: 'POST', body: JSON.stringify(r) }}).then((x) => x.text())"
    )
}

/// Records posted results in one run; failed stays failed for the lifetime of the server.
pub struct AxeRecorder {
    pub project_root: PathBuf,
    pub run_id: String,
    pub check_id: String,
    scans: Vec<(CheckOutcome, String)>,
}

impl AxeRecorder {
    /// Fails early when the run or the check does not exist.
    pub fn new(project_root: &Path, run_id: &str, check_id: &str) -> Result<Self> {
        let (_, run) = load_run(project_root, run_id)?;
        if !run.checks.iter().any(|c| c.id == check_id) {
            bail!("Check '{check_id}' not found in run '{run_id}'.");
        }
        Ok(Self {
            project_root: project_root.to_path_buf(),
            run_id: run_id.to_string(),
            check_id: check_id.to_string(),
            scans: Vec::new(),
        })
    }

    /// Stores the result as evidence and sets the check. Returns a one-line summary.
    pub fn record(&mut self, result: &Value) -> Result<String> {
        let (outcome, note) = evaluate(result)?;
        let note = redact(&note).into_owned();
        // Stored with `/` on every platform, like the other evidence paths in run.json.
        let rel = format!(
            "{AQK_DIR}/runs/{}/evidence/axe-{}.json",
            self.run_id,
            chrono::Utc::now().timestamp_millis()
        );
        let abs = self.project_root.join(&rel);
        fs::create_dir_all(abs.parent().expect("evidence path has a parent"))?;
        let mut evidence = json!({
            "url": result.get("url"),
            "timestamp": result.get("timestamp"),
            "testEngine": result.get("testEngine"),
            "violations": result.get("violations"),
            "incomplete": result.get("incomplete"),
        });
        // Node `html` and `failureSummary` can carry form values, tokens or addresses.
        redact_json(&mut evidence);
        fs::write(&abs, serde_json::to_string_pretty(&evidence)?)?;

        self.scans.push((outcome, note));
        let overall = if self.scans.iter().any(|(o, _)| *o == CheckOutcome::Failed) {
            CheckOutcome::Failed
        } else {
            CheckOutcome::Passed
        };
        let summary = self
            .scans
            .iter()
            .map(|(_, n)| n.as_str())
            .collect::<Vec<_>>()
            .join(" | ");
        let full_note = format!(
            "axe-core {AXE_VERSION}, {} scan(s), fails on critical/serious: {summary}",
            self.scans.len()
        );
        let (_, mut run) = load_run(&self.project_root, &self.run_id)?;
        set_check(
            &mut run,
            &self.check_id,
            overall,
            Some(full_note),
            Some(rel.clone()),
            None,
        )?;
        save_run(&self.project_root, &run)?;
        let last = &self.scans[self.scans.len() - 1];
        Ok(format!(
            "{}: {} -> {} (this scan: {}; evidence {})",
            self.run_id, self.check_id, overall, last.1, rel
        ))
    }
}

/// Serves `GET /axe.min.js` and `POST /result` until the process ends (or `max_requests`).
pub fn serve(
    listener: TcpListener,
    recorder: &mut AxeRecorder,
    max_requests: Option<usize>,
    mut log: impl FnMut(&str),
) -> Result<()> {
    let mut handled = 0;
    for stream in listener.incoming() {
        let stream = match stream {
            Ok(s) => s,
            Err(e) => {
                log(&format!("connection failed: {e}"));
                continue;
            }
        };
        if let Err(e) = handle(stream, recorder, &mut log) {
            log(&format!("request failed: {e:#}"));
        }
        handled += 1;
        if max_requests.is_some_and(|m| handled >= m) {
            break;
        }
    }
    Ok(())
}

fn handle(stream: TcpStream, recorder: &mut AxeRecorder, log: &mut impl FnMut(&str)) -> Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut request_line = String::new();
    reader.read_line(&mut request_line)?;
    let mut parts = request_line.split_whitespace();
    let (method, path) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    let mut content_length = 0usize;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        if let Some((k, v)) = line.split_once(':')
            && k.eq_ignore_ascii_case("content-length")
        {
            content_length = v.trim().parse().unwrap_or(0);
        }
    }
    let mut out = stream;
    match (method, path) {
        ("OPTIONS", _) => respond(&mut out, "204 No Content", "text/plain", b""),
        ("GET", "/axe.min.js") => respond(&mut out, "200 OK", "application/javascript", AXE_JS),
        ("POST", "/result") => {
            if content_length > MAX_BODY {
                return respond(
                    &mut out,
                    "413 Payload Too Large",
                    "text/plain",
                    b"too large",
                );
            }
            let mut body = vec![0; content_length];
            reader.read_exact(&mut body)?;
            let result = serde_json::from_slice::<Value>(&body)
                .context("body is not JSON")
                .and_then(|v| recorder.record(&v));
            match result {
                Ok(summary) => {
                    log(&summary);
                    respond(&mut out, "200 OK", "text/plain", summary.as_bytes())
                }
                Err(e) => {
                    let msg = format!("{e:#}");
                    respond(&mut out, "400 Bad Request", "text/plain", msg.as_bytes())
                }
            }
        }
        _ => respond(&mut out, "404 Not Found", "text/plain", b"not found"),
    }
}

fn respond(out: &mut TcpStream, status: &str, content_type: &str, body: &[u8]) -> Result<()> {
    write!(
        out,
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\n\
Access-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\n\
Access-Control-Allow-Headers: Content-Type\r\nAccess-Control-Allow-Private-Network: true\r\n\
Cache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    out.write_all(body)?;
    out.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serious_violation_fails_moderate_passes() {
        let r = json!({"url": "http://x/", "violations": [{"id": "label", "impact": "serious"}], "incomplete": [{}]});
        let (o, note) = evaluate(&r).unwrap();
        assert_eq!(o, CheckOutcome::Failed);
        assert_eq!(
            note,
            "http://x/: 1 violation(s): label (serious); 1 rule(s) need manual review"
        );
        let r = json!({"url": "http://x/", "violations": [{"id": "region", "impact": "moderate"}]});
        assert_eq!(evaluate(&r).unwrap().0, CheckOutcome::Passed);
        assert!(evaluate(&json!({"foo": 1})).is_err());
    }

    #[test]
    fn bundled_axe_matches_version() {
        let head = std::str::from_utf8(&AXE_JS[..40]).unwrap();
        assert!(head.contains(&format!("axe v{AXE_VERSION}")), "{head}");
    }
}
