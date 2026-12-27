//! Masks secrets and e-mail addresses in text before it is stored in a run or written to an
//! artifact. Detection is pattern based and deliberately conservative: it catches common
//! credential shapes and `key=value` pairs, not every conceivable secret. Addresses at reserved
//! example domains, obvious placeholders (`<token>`, `***`, `${VAR}`) and the project's
//! `testing.redaction_allow` entries stay readable.

use std::borrow::Cow;
use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{LazyLock, RwLock};

use crate::models::RunRecord;
use regex::{Captures, Regex};
use serde_json::Value;

const MASK: &str = "[redacted]";
const MASK_EMAIL: &str = "[redacted-email]";

/// Values masked by [`redact`] in this process since the last [`take_masked_count`].
static MASKED: AtomicUsize = AtomicUsize::new(0);

/// Returns and resets the number of values masked in this process. The CLI uses it for its
/// one-line notice.
pub fn take_masked_count() -> usize {
    MASKED.swap(0, Ordering::Relaxed)
}

/// Values the project declared harmless (`testing.redaction_allow`); compared case-insensitively.
/// An entry starting with `@` allows every address at that domain.
static ALLOW: RwLock<Vec<String>> = RwLock::new(Vec::new());

/// Sets the project's allow list. [`crate::project::load_project`] calls it, so every command
/// that works on a project uses that project's list.
pub fn set_allowlist(entries: &[String]) {
    let entries = entries
        .iter()
        .map(|e| e.trim().to_lowercase())
        .filter(|e| !e.is_empty());
    *ALLOW.write().unwrap_or_else(|e| e.into_inner()) = entries.collect();
}

fn allowed(value: &str) -> bool {
    let value = value.to_lowercase();
    ALLOW
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .any(|entry| *entry == value || (entry.starts_with('@') && value.ends_with(entry.as_str())))
}

/// Domains reserved for documentation and tests (RFC 2606, RFC 6761).
fn example_address(email: &str) -> bool {
    let domain = email.rsplit('@').next().unwrap_or_default().to_lowercase();
    ["example.com", "example.org", "example.net"].contains(&domain.as_str())
        || [".example", ".test", ".invalid", ".localhost"]
            .iter()
            .any(|tld| domain.ends_with(tld))
        || ["example.com", "example.org", "example.net"]
            .iter()
            .any(|d| domain.ends_with(&format!(".{d}")))
}

/// A value that only stands in for a secret: `<token>`, `***`, `xxxx`, `${VAR}`, `$VAR`,
/// `{{fixture.x}}`.
fn placeholder(value: &str) -> bool {
    let v = value.trim();
    (v.starts_with('<') && v.ends_with('>'))
        || (v.starts_with("${") && v.ends_with('}'))
        || (v.starts_with("{{") && v.ends_with("}}"))
        || (v.len() > 1
            && v.starts_with('$')
            && v[1..]
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'))
        || (v.len() >= 3 && v.chars().all(|c| c == '*'))
        || (v.len() >= 3 && v.chars().all(|c| c == 'x' || c == 'X'))
}

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("valid redaction pattern")
}

/// Token shapes that are secrets on their own.
static TOKENS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    vec![
        re(r"-----BEGIN [A-Z ]*PRIVATE KEY-----[\s\S]*?(?:-----END [A-Z ]*PRIVATE KEY-----|$)"),
        re(r"\beyJ[A-Za-z0-9_-]{5,}\.[A-Za-z0-9_-]{5,}\.[A-Za-z0-9_-]*"),
        re(r"\b(?:gh[pousr]_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,})"),
        re(r"\b(?:AKIA|ASIA)[A-Z0-9]{16}\b"),
        re(r"\bsk-(?:ant-)?[A-Za-z0-9_-]{16,}"),
        re(r"\bxox[baprs]-[A-Za-z0-9-]{10,}"),
    ]
});

static BEARER: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)\b(bearer\s+)([A-Za-z0-9._~+/=-]{8,})"));

static KEY_VALUE: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r#"(?i)\b([A-Za-z0-9_-]*(?:password|passwd|pwd|secret|token|api_key|apikey|access_key|client_secret|private_key)["']?\s*[=:]\s*)("[^"]*"|'[^']*'|[^\s,;&"']+)"#,
    )
});

static EMAIL: LazyLock<Regex> =
    LazyLock::new(|| re(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)*\.[A-Za-z]{2,}"));

fn apply<'a>(
    text: Cow<'a, str>,
    regex: &Regex,
    count: &Cell<usize>,
    replace: impl Fn(&Captures) -> Option<String>,
) -> Cow<'a, str> {
    let before = count.get();
    let out = regex.replace_all(&text, |caps: &Captures| match replace(caps) {
        Some(s) => {
            count.set(count.get() + 1);
            s
        }
        None => caps[0].to_string(),
    });
    if count.get() == before {
        return text;
    }
    Cow::Owned(out.into_owned())
}

/// Masks secrets and e-mail addresses; the input is returned unchanged (borrowed) when there
/// is nothing to mask. Masked values are counted for [`take_masked_count`].
pub fn redact(text: &str) -> Cow<'_, str> {
    let count = Cell::new(0);
    let mut out = Cow::Borrowed(text);
    for regex in TOKENS.iter() {
        out = apply(out, regex, &count, |c| {
            (!allowed(&c[0])).then(|| MASK.to_string())
        });
    }
    out = apply(out, &BEARER, &count, |c| {
        // A plain word after "bearer" is prose, not a token.
        let token = &c[2];
        let prose = token.len() < 20 && token.chars().all(|ch| ch.is_ascii_alphabetic());
        (!prose && !allowed(token)).then(|| format!("{}{MASK}", &c[1]))
    });
    out = apply(out, &KEY_VALUE, &count, |c| {
        let value = &c[2];
        let (quote, inner) = match value.chars().next() {
            Some(q @ ('"' | '\'')) => (q.to_string(), &value[1..value.len() - 1]),
            _ => (String::new(), value),
        };
        if inner.is_empty()
            || inner.starts_with("[redacted")
            || placeholder(inner)
            || allowed(inner)
        {
            return None;
        }
        Some(format!("{}{quote}{MASK}{quote}", &c[1]))
    });
    out = apply(out, &EMAIL, &count, |c| {
        (!example_address(&c[0]) && !allowed(&c[0])).then(|| MASK_EMAIL.to_string())
    });
    MASKED.fetch_add(count.get(), Ordering::Relaxed);
    out
}

/// Redacts an optional text field in place.
pub fn redact_opt(text: &mut Option<String>) {
    if let Some(t) = text {
        redact_in_place(t);
    }
}

/// Redacts a text field in place.
pub fn redact_in_place(text: &mut String) {
    if let Cow::Owned(s) = redact(text) {
        *text = s;
    }
}

/// Evidence is a file path or a URL. Only URLs are masked: a masked path would no longer point
/// to its file.
fn redact_evidence(evidence: &mut [String]) {
    for e in evidence.iter_mut().filter(|e| e.contains("://")) {
        redact_in_place(e);
    }
}

/// Masks the free text of a run: warnings, check titles, notes and recorded steps, finding text
/// and evidence URLs. `save_run` calls it, so every path that stores a run is covered.
pub fn redact_run(run: &mut RunRecord) {
    run.warnings.iter_mut().for_each(redact_in_place);
    for check in &mut run.checks {
        redact_in_place(&mut check.title);
        redact_opt(&mut check.note);
        redact_evidence(&mut check.evidence);
        if let Some(step) = &mut check.step {
            step.target.iter_mut().for_each(redact_json);
            step.value.iter_mut().for_each(redact_json);
        }
    }
    for finding in &mut run.findings {
        redact_in_place(&mut finding.title);
        redact_in_place(&mut finding.expected);
        redact_in_place(&mut finding.observed);
        redact_opt(&mut finding.recommendation);
        finding.steps.iter_mut().for_each(redact_in_place);
        redact_evidence(&mut finding.evidence);
        if let Some(acceptance) = &mut finding.acceptance {
            redact_in_place(&mut acceptance.reason);
            redact_in_place(&mut acceptance.accepted_by);
        }
    }
}

/// Redacts every string value (not keys) of a JSON document in place.
pub fn redact_json(value: &mut Value) {
    match value {
        Value::String(s) => redact_in_place(s),
        Value::Array(items) => items.iter_mut().for_each(redact_json),
        Value::Object(map) => map.values_mut().for_each(redact_json),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(s: &str) -> String {
        redact(s).into_owned()
    }

    #[test]
    fn masks_email() {
        assert_eq!(
            r("mail me at jane.doe+qa@example.co.uk now"),
            "mail me at [redacted-email] now"
        );
    }

    #[test]
    fn masks_bearer_token_and_keeps_scheme() {
        assert_eq!(
            r("Authorization: Bearer abc123.def456-xyz"),
            "Authorization: Bearer [redacted]"
        );
        assert_eq!(r("sent bearer Zm9vYmFyMTIzNDU2"), "sent bearer [redacted]");
        assert_eq!(
            r("a bearer authentication scheme"),
            "a bearer authentication scheme"
        );
    }

    #[test]
    fn masks_key_value_pairs() {
        assert_eq!(r("password=hunter2"), "password=[redacted]");
        assert_eq!(r("PASSWORD: hunter2 next"), "PASSWORD: [redacted] next");
        assert_eq!(r("db_passwd = s3cret!"), "db_passwd = [redacted]");
        assert_eq!(r("pwd=x&user=bob"), "pwd=[redacted]&user=bob");
        assert_eq!(
            r("api_key=k1, apikey: k2"),
            "api_key=[redacted], apikey: [redacted]"
        );
        assert_eq!(r("GITHUB_TOKEN=abc"), "GITHUB_TOKEN=[redacted]");
        assert_eq!(r("client_secret: 'a b c'"), "client_secret: '[redacted]'");
        assert_eq!(
            r(r#"{"access_key": "AK 1"}"#),
            r#"{"access_key": "[redacted]"}"#
        );
        assert_eq!(
            r("private_key=abc secret=def"),
            "private_key=[redacted] secret=[redacted]"
        );
    }

    #[test]
    fn masks_token_shapes() {
        let jwt = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjMifQ.c2lnbmF0dXJl";
        assert_eq!(r(&format!("jwt {jwt} end")), "jwt [redacted] end");
        let gh = format!("ghp_{}", "a1B2".repeat(9));
        assert_eq!(r(&format!("t {gh}")), "t [redacted]");
        assert_eq!(r("github_pat_11ABCDEFG0abcdefghijkl_mnop"), "[redacted]");
        assert_eq!(r("id AKIAIOSFODNN7EXAMPLE."), "id [redacted].");
        assert_eq!(r("key ASIAIOSFODNN7EXAMPLE"), "key [redacted]");
        assert_eq!(r("sk-abcdefghijklmnop1234"), "[redacted]");
        assert_eq!(r("sk-ant-api03-abcdefghijklmnop_1234"), "[redacted]");
        assert_eq!(r("xoxb-1234567890-abcdefghij"), "[redacted]");
        assert_eq!(
            r("a\n-----BEGIN RSA PRIVATE KEY-----\nMIIB\nabc\n-----END RSA PRIVATE KEY-----\nb"),
            "a\n[redacted]\nb"
        );
    }

    #[test]
    fn leaves_normal_text_unchanged() {
        for s in [
            "The login button is not reachable by keyboard.",
            "See https://example.com/docs/page?id=5#top for details",
            "https://user.example.com/path",
            "aqk 0.2.0, axe-core 4.14.1, node v22.1.0",
            "Check a11y-05 failed; see AQK-0001 and run-20260101-120000-abc123",
            "Token handling is described in the guide; the secret sauce stays.",
            "password field is empty, password=",
            "task-force and disk-based storage",
            "password=[redacted]",
        ] {
            assert!(matches!(redact(s), Cow::Borrowed(_)), "changed: {s}");
        }
    }

    #[test]
    fn keeps_example_addresses_and_placeholders() {
        for s in [
            "log in as test@example.com",
            "qa@staging.example.org and bob@shop.test",
            "token=<your-token>",
            "password: ***",
            "api_key=${API_KEY}",
            "secret=$CLIENT_SECRET",
            "password={{fixture.password}}",
            "token=xxxx",
        ] {
            assert!(matches!(redact(s), Cow::Borrowed(_)), "changed: {s}");
        }
        assert_eq!(r("mail jane@example.co.uk"), "mail [redacted-email]");
        assert_eq!(r("token=xyz"), "token=[redacted]");
    }

    #[test]
    fn allowlist_keeps_declared_values() {
        set_allowlist(&["demo-token-123".into(), "@acme-demo.de".into()]);
        let kept = r("token=demo-token-123, mail qa@ACME-demo.de");
        let masked = r("token=other, mail qa@acme.de");
        set_allowlist(&[]);
        assert_eq!(kept, "token=demo-token-123, mail qa@ACME-demo.de");
        assert_eq!(masked, "token=[redacted], mail [redacted-email]");
    }

    #[test]
    fn redacts_json_string_values() {
        let mut v = serde_json::json!({
            "nodes": [{"html": "<input value=\"a@b.de\">", "failureSummary": "token=abc"}],
            "n": 3
        });
        redact_json(&mut v);
        assert_eq!(v["nodes"][0]["html"], "<input value=\"[redacted-email]\">");
        assert_eq!(v["nodes"][0]["failureSummary"], "token=[redacted]");
        assert_eq!(v["n"], 3);
    }
}
