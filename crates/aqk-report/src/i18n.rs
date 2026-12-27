//! String table for the human-facing report text. Languages other than English
//! and German fall back to English.

use crate::TrendMetric;
use aqk_core::models::{FindingStatus, NotCheckedReason, Resolution, Severity};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    En,
    De,
}

impl Lang {
    /// Resolves a `review.language` code (`de`, `de-AT`, ...). The flag is true
    /// when the code is not supported and English is used instead.
    pub fn resolve(code: &str) -> (Self, bool) {
        let primary = code.split('-').next().unwrap_or("").to_ascii_lowercase();
        match primary.as_str() {
            "en" => (Self::En, false),
            "de" => (Self::De, false),
            _ => (Self::En, true),
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::De => "de",
        }
    }

    fn pick(self, en: &'static str, de: &'static str) -> &'static str {
        match self {
            Self::En => en,
            Self::De => de,
        }
    }

    pub fn report_title(self) -> &'static str {
        self.pick("Quality Report", "Qualitätsbericht")
    }
    pub fn html_title(self) -> &'static str {
        self.pick("AQK Quality Report", "AQK-Qualitätsbericht")
    }
    pub fn run_id(self) -> &'static str {
        self.pick("Run ID", "Lauf-ID")
    }
    pub fn run(self) -> &'static str {
        self.pick("Run", "Lauf")
    }
    pub fn mode(self) -> &'static str {
        self.pick("Mode", "Modus")
    }
    pub fn commit(self) -> &'static str {
        "Commit"
    }
    pub fn unknown(self) -> &'static str {
        self.pick("unknown", "unbekannt")
    }
    pub fn release_status(self) -> &'static str {
        self.pick("Release Status", "Release-Status")
    }
    pub fn summary(self) -> &'static str {
        self.pick("Summary", "Zusammenfassung")
    }
    pub fn metric(self) -> &'static str {
        self.pick("Metric", "Kennzahl")
    }
    pub fn value(self) -> &'static str {
        self.pick("Value", "Wert")
    }
    pub fn passed(self) -> &'static str {
        self.pick("Passed", "Bestanden")
    }
    pub fn failed(self) -> &'static str {
        self.pick("Failed", "Fehlgeschlagen")
    }
    pub fn not_checked(self) -> &'static str {
        self.pick("Not Checked", "Nicht geprüft")
    }
    pub fn warnings(self) -> &'static str {
        self.pick("Run Warnings", "Hinweise zum Lauf")
    }
    pub fn not_checked_by_reason(self) -> &'static str {
        self.pick("Not Checked by Reason", "Nicht geprüft nach Grund")
    }
    pub fn step_resolution(self) -> &'static str {
        self.pick("Step Resolution", "Auflösung der Schritte")
    }
    pub fn resolution_label(self, r: Resolution) -> &'static str {
        match r {
            Resolution::Cache => self.pick("From cache", "Aus dem Cache"),
            Resolution::Agent => self.pick("Resolved by agent", "Vom Agenten aufgelöst"),
            Resolution::Scenario => {
                self.pick("Scenario's own target", "Eigenes Ziel des Szenarios")
            }
        }
    }
    pub fn not_checked_reason(self, reason: Option<NotCheckedReason>) -> &'static str {
        match reason {
            None => self.pick("No reason given", "Kein Grund angegeben"),
            Some(NotCheckedReason::NoEvidence) => self.pick("No evidence", "Kein Nachweis"),
            Some(NotCheckedReason::BlockedLogin) => {
                self.pick("Blocked by login", "Durch Login blockiert")
            }
            Some(NotCheckedReason::BlockedApproval) => {
                self.pick("Blocked, approval missing", "Blockiert, Freigabe fehlt")
            }
            Some(NotCheckedReason::BlockedByFailure) => self.pick(
                "Blocked by an earlier failure",
                "Durch frühere Fehler blockiert",
            ),
            Some(NotCheckedReason::ToolMissing) => self.pick("Tool missing", "Werkzeug fehlt"),
            Some(NotCheckedReason::OutOfScope) => self.pick("Out of scope", "Nicht im Umfang"),
            Some(NotCheckedReason::Other) => self.pick("Other", "Sonstiges"),
        }
    }
    pub fn na(self) -> &'static str {
        self.pick("N/A", "Nicht anwendbar")
    }
    pub fn pass_rate_executed_only(self) -> &'static str {
        self.pick(
            "Pass Rate (executed only)",
            "Erfolgsquote (nur ausgeführte Prüfpunkte)",
        )
    }
    pub fn pass_rate_executed(self) -> &'static str {
        self.pick("Pass Rate (Executed)", "Erfolgsquote (ausgeführt)")
    }
    pub fn pass_rate(self) -> &'static str {
        self.pick("Pass Rate", "Erfolgsquote")
    }
    pub fn no_executed_checks(self) -> &'static str {
        self.pick(
            "N/A (no executed checks)",
            "k. A. (keine Prüfpunkte ausgeführt)",
        )
    }
    pub fn rate_na(self) -> &'static str {
        self.pick("N/A", "k. A.")
    }
    pub fn rate_not_checked(self) -> &'static str {
        self.pick("not checked", "nicht geprüft")
    }
    pub fn categories(self) -> &'static str {
        self.pick("Categories", "Kategorien")
    }
    pub fn category(self) -> &'static str {
        self.pick("Category", "Kategorie")
    }
    pub fn findings(self) -> &'static str {
        self.pick("Findings", "Befunde")
    }
    pub fn no_findings(self) -> &'static str {
        self.pick(
            "No findings recorded in this run.",
            "In diesem Lauf wurden keine Befunde erfasst.",
        )
    }
    pub fn status(self) -> &'static str {
        "Status"
    }
    pub fn expected(self) -> &'static str {
        self.pick("Expected", "Erwartet")
    }
    pub fn observed(self) -> &'static str {
        self.pick("Observed", "Beobachtet")
    }
    pub fn reproducible(self) -> &'static str {
        self.pick("Reproducible", "Reproduzierbar")
    }
    pub fn yes_no(self, value: bool) -> &'static str {
        match (value, self) {
            (true, Lang::De) => "ja",
            (false, Lang::De) => "nein",
            (true, _) => "true",
            (false, _) => "false",
        }
    }
    pub fn steps_to_reproduce(self) -> &'static str {
        self.pick("Steps to reproduce", "Schritte zum Nachstellen")
    }
    pub fn recommendation(self) -> &'static str {
        self.pick("Recommendation", "Empfehlung")
    }
    pub fn accepted_risk(self) -> &'static str {
        self.pick("Accepted risk", "Akzeptiertes Risiko")
    }
    pub fn accepted_by_until(self, by: &str, expires: chrono::NaiveDate) -> String {
        match self {
            Self::En => format!("accepted by {by}, valid until {expires}"),
            Self::De => format!(
                "akzeptiert von {by}, gültig bis {}",
                expires.format("%d.%m.%Y")
            ),
        }
    }
    pub fn evidence(self) -> &'static str {
        self.pick("Evidence", "Belege")
    }
    pub fn visual_evidence(self) -> &'static str {
        self.pick("Visual Evidence", "Visuelle Belege")
    }

    pub fn pr_pass_rate(self) -> &'static str {
        self.pick("Pass rate (executed)", "Erfolgsquote (ausgeführt)")
    }
    pub fn pr_checks(self) -> &'static str {
        self.pick("Checks", "Prüfpunkte")
    }
    pub fn pr_check_counts(
        self,
        passed: usize,
        failed: usize,
        not_checked: usize,
        na: usize,
    ) -> String {
        match self {
            Self::En => {
                format!("{passed} passed · {failed} failed · {not_checked} not checked · {na} N/A")
            }
            Self::De => format!(
                "{passed} bestanden · {failed} fehlgeschlagen · {not_checked} nicht geprüft · {na} nicht anwendbar"
            ),
        }
    }
    pub fn pr_compared_to(self) -> &'static str {
        self.pick("Compared to", "Verglichen mit")
    }
    pub fn pr_comparison(
        self,
        new: usize,
        resolved: usize,
        failing: usize,
        passing: usize,
    ) -> String {
        match self {
            Self::En => format!(
                "new: {new}, resolved: {resolved}, newly failing: {failing}, newly passing: {passing}"
            ),
            Self::De => format!(
                "neu: {new}, behoben: {resolved}, neu fehlgeschlagen: {failing}, neu bestanden: {passing}"
            ),
        }
    }
    pub fn pr_active_findings(self) -> &'static str {
        self.pick("Active Findings", "Aktive Befunde")
    }
    pub fn pr_more(self, n: usize) -> String {
        match self {
            Self::En => format!("… and {n} more"),
            Self::De => format!("… und {n} weitere"),
        }
    }

    pub fn trend_title(self) -> &'static str {
        self.pick("Quality Trend", "Qualitätsverlauf")
    }
    pub fn trend_timeline(self) -> &'static str {
        self.pick("Timeline", "Verlauf")
    }
    pub fn trend_delta(self) -> &'static str {
        self.pick(
            "Change, oldest to newest run",
            "Veränderung, ältester zum neuesten Lauf",
        )
    }
    pub fn trend_no_runs(self) -> &'static str {
        self.pick(
            "No runs match the filter; there is nothing to compare.",
            "Keine Läufe entsprechen dem Filter; es gibt nichts zu vergleichen.",
        )
    }
    pub fn trend_one_run(self) -> &'static str {
        self.pick(
            "Only one run matches the filter; a trend needs at least two runs.",
            "Nur ein Lauf entspricht dem Filter; für einen Verlauf sind mindestens zwei Läufe nötig.",
        )
    }
    pub fn trend_window(self, n: usize) -> String {
        match self {
            Self::En => format!("{n} runs in the window"),
            Self::De => format!("{n} Läufe im Zeitfenster"),
        }
    }
    pub fn trend_from_to(self, from: &str, to: &str) -> String {
        match self {
            Self::En => format!("From `{from}` to `{to}`"),
            Self::De => format!("Von `{from}` bis `{to}`"),
        }
    }
    pub fn trend_regressions(self) -> &'static str {
        self.pick("Regressions", "Verschlechterungen")
    }
    pub fn trend_no_regressions(self) -> &'static str {
        self.pick(
            "No regressions between the oldest and the newest run.",
            "Keine Verschlechterungen zwischen ältestem und neuestem Lauf.",
        )
    }
    pub fn trend_regression_flag(self) -> &'static str {
        self.pick("REGRESSION", "VERSCHLECHTERUNG")
    }
    pub fn timestamp(self) -> &'static str {
        self.pick("Timestamp", "Zeitpunkt")
    }
    pub fn open_findings(self) -> &'static str {
        self.pick("Open findings", "Offene Befunde")
    }
    pub fn gate(self) -> &'static str {
        "Gate"
    }
    pub fn oldest(self) -> &'static str {
        self.pick("Oldest", "Ältester")
    }
    pub fn newest(self) -> &'static str {
        self.pick("Newest", "Neuester")
    }
    pub fn change(self) -> &'static str {
        self.pick("Change", "Änderung")
    }
    pub fn trend_evidence(self) -> &'static str {
        self.pick(
            "Warnings and motion/rendering evidence",
            "Hinweise und Nachweise zu Bewegung/Rendering",
        )
    }
    pub fn trend_evidence_note(self) -> &'static str {
        self.pick(
            "Shown for information; these counts do not change the pass rate, which only counts executed checks (passed + failed).",
            "Nur zur Information; diese Zahlen ändern die Erfolgsquote nicht, sie zählt nur ausgeführte Prüfpunkte (bestanden + fehlgeschlagen).",
        )
    }
    pub fn run_warnings_count(self) -> &'static str {
        self.pick("Warnings", "Hinweise")
    }
    pub fn motion_checks(self) -> &'static str {
        self.pick("Motion/rendering checks", "Bewegung/Rendering-Prüfpunkte")
    }
    pub fn motion_failed(self) -> &'static str {
        self.pick(
            "Motion/rendering failed",
            "Bewegung/Rendering fehlgeschlagen",
        )
    }
    pub fn trend_metric(self, m: TrendMetric) -> &'static str {
        match m {
            TrendMetric::PassRate => self.pass_rate(),
            TrendMetric::Failed => self.failed(),
            TrendMetric::NotChecked => self.not_checked(),
            TrendMetric::OpenCritical => self.severity(Severity::Critical),
            TrendMetric::OpenMajor => self.severity(Severity::Major),
            TrendMetric::OpenMinor => self.severity(Severity::Minor),
            TrendMetric::OpenImprovement => self.severity(Severity::Improvement),
            TrendMetric::Warnings => self.run_warnings_count(),
            TrendMetric::MotionFailed => self.motion_failed(),
            TrendMetric::Gate => self.gate(),
        }
    }

    pub fn release_status_name(self, status: crate::ReleaseStatus) -> &'static str {
        use crate::ReleaseStatus::*;
        match (self, status) {
            (Self::En, Ready) => "READY",
            (Self::En, Blocked) => "BLOCKED",
            (Self::En, Incomplete) => "INCOMPLETE",
            (Self::De, Ready) => "BEREIT",
            (Self::De, Blocked) => "BLOCKIERT",
            (Self::De, Incomplete) => "UNVOLLSTÄNDIG",
        }
    }

    /// Severity display name; the P0 to P3 mapping is language independent.
    pub fn severity(self, sev: Severity) -> &'static str {
        match self {
            Self::En => sev.display_label(),
            Self::De => match sev {
                Severity::Critical => "P0 Kritisch",
                Severity::Major => "P1 Schwerwiegend",
                Severity::Minor => "P2 Gering",
                Severity::Improvement => "P3 Verbesserung",
            },
        }
    }

    /// Finding status display name. English keeps the existing identifier form.
    pub fn finding_status(self, status: FindingStatus) -> String {
        match self {
            // The value the CLI and run.json use, e.g. `retested_pass`.
            Self::En => serde_json::to_value(status)
                .ok()
                .and_then(|v| v.as_str().map(str::to_string))
                .unwrap_or_default(),
            Self::De => match status {
                FindingStatus::Open => "Offen",
                FindingStatus::Confirmed => "Bestätigt",
                FindingStatus::RetestedPass => "Erneut geprüft, bestanden",
                FindingStatus::WontFix => "Wird nicht behoben",
                FindingStatus::Duplicate => "Duplikat",
                FindingStatus::AcceptedRisk => "Akzeptiertes Risiko",
            }
            .to_string(),
        }
    }

    fn finding_status_word(self, key: &str) -> String {
        match self {
            Self::En => key.to_string(),
            Self::De => match key {
                "open" => "offen",
                "confirmed" => "bestätigt",
                "wont_fix" => "wird nicht behoben",
                "duplicate" => "Duplikat",
                "accepted_risk expired" => "Risikoakzeptanz abgelaufen",
                other => other,
            }
            .to_string(),
        }
    }

    // Release reasons.
    pub fn reason_blocked_findings(self, parts: &[String]) -> String {
        format!(
            "{}{}",
            self.pick("Release blocked: ", "Release blockiert: "),
            parts.join(", ")
        )
    }
    pub fn reason_finding_part(self, n: usize, sev: Severity, statuses: &[&str]) -> String {
        match self {
            Self::En => format!(
                "{n} {sev} finding(s) not retested ({})",
                statuses.join(", ")
            ),
            Self::De => format!(
                "{n} Befund(e) {} nicht erneut geprüft ({})",
                self.severity(sev),
                statuses
                    .iter()
                    .map(|s| self.finding_status_word(s))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        }
    }
    pub fn reason_failed_checks(self, n: usize) -> String {
        match self {
            Self::En => format!("Release blocked: {n} failed check(s) in run"),
            Self::De => format!("Release blockiert: {n} fehlgeschlagene(r) Prüfpunkt(e) im Lauf"),
        }
    }
    pub fn reason_not_checked(self, n: usize) -> String {
        match self {
            Self::En => format!("Release incomplete: {n} check(s) marked not_checked"),
            Self::De => {
                format!("Release unvollständig: {n} Prüfpunkt(e) als nicht geprüft markiert")
            }
        }
    }
    pub fn reason_min_checked(self, evaluated: usize, total: usize, min_percent: f64) -> String {
        match self {
            Self::En => format!(
                "Release incomplete: {evaluated} of {total} check(s) evaluated; the workflow requires at least {min_percent:.0}%"
            ),
            Self::De => format!(
                "Release unvollständig: {evaluated} von {total} Prüfpunkt(en) bewertet; der Workflow verlangt mindestens {min_percent:.0} %"
            ),
        }
    }
    pub fn reason_zero_executed(self) -> String {
        self.pick(
            "Release incomplete: zero checks were executed",
            "Release unvollständig: es wurde kein Prüfpunkt ausgeführt",
        )
        .to_string()
    }
    pub fn reason_ready_with_failed(self, labels: &str, failed: usize) -> String {
        match self {
            Self::En => format!(
                "Release ready: no unretested {labels} findings; {failed} failed check(s) are tied to non-blocking findings."
            ),
            Self::De => format!(
                "Release bereit: keine nicht erneut geprüften Befunde ({labels}); {failed} fehlgeschlagene(r) Prüfpunkt(e) hängen an nicht blockierenden Befunden."
            ),
        }
    }
    /// Suffix for a ready gate that lets accepted risks pass; empty when there are none.
    pub fn reason_accepted_risks(self, n: usize) -> String {
        match (n, self) {
            (0, _) => String::new(),
            (n, Self::En) => format!(" {n} finding(s) pass as accepted risk."),
            (n, Self::De) => format!(" {n} Befund(e) gelten als akzeptiertes Risiko."),
        }
    }
    pub fn reason_ready(self, labels: &str) -> String {
        match self {
            Self::En => format!(
                "Release ready: no unretested {labels} findings and all executed checks passed."
            ),
            Self::De => format!(
                "Release bereit: keine nicht erneut geprüften Befunde ({labels}) und alle ausgeführten Prüfpunkte bestanden."
            ),
        }
    }
}
