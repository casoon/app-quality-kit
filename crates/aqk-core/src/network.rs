//! Network bounds for agent and automated runs: only local hosts and hosts listed in
//! `testing.allowed_hosts` may be opened.

/// Hosts that are always allowed. `*.` entries match subdomains only.
pub const LOCAL_HOSTS: &[&str] = &["localhost", "127.0.0.1", "::1", "*.localhost", "*.test"];

/// Splits an http(s) URL into host (without IPv6 brackets) and port (scheme default if absent).
pub fn host_port(url: &str) -> Option<(String, u16)> {
    let (rest, default_port) = if let Some(r) = url.strip_prefix("http://") {
        (r, 80)
    } else {
        (url.strip_prefix("https://")?, 443)
    };
    let authority = rest.split(['/', '?', '#']).next()?;
    let authority = authority.rsplit('@').next()?;
    if let Some(v6) = authority.strip_prefix('[') {
        let (host, after) = v6.split_once(']')?;
        let port = match after.strip_prefix(':') {
            Some(p) => p.parse().ok()?,
            None => default_port,
        };
        return Some((host.to_string(), port));
    }
    match authority.split_once(':') {
        Some((host, port)) if !host.is_empty() => Some((host.to_string(), port.parse().ok()?)),
        None if !authority.is_empty() => Some((authority.to_string(), default_port)),
        _ => None,
    }
}

/// Splits an allow-list entry into pattern and optional port.
/// Accepts `host`, `host:port`, `*.host`, `[::1]:port` and a bare IPv6 address.
fn split_entry(entry: &str) -> (String, Option<u16>) {
    let entry = entry.trim().to_ascii_lowercase();
    if let Some(v6) = entry.strip_prefix('[')
        && let Some((host, after)) = v6.split_once(']')
    {
        return (
            host.to_string(),
            after.strip_prefix(':').and_then(|p| p.parse().ok()),
        );
    }
    if entry.matches(':').count() == 1
        && let Some((host, port)) = entry.split_once(':')
        && let Ok(port) = port.parse()
    {
        return (host.to_string(), Some(port));
    }
    (entry, None)
}

fn entry_matches(entry: &str, host: &str, port: u16) -> bool {
    let (pattern, entry_port) = split_entry(entry);
    if entry_port.is_some_and(|p| p != port) {
        return false;
    }
    match pattern.strip_prefix("*.") {
        Some(suffix) => host
            .strip_suffix(suffix)
            .is_some_and(|prefix| prefix.len() > 1 && prefix.ends_with('.')),
        None => pattern == host,
    }
}

/// Whether `url` targets a local host or one in `allowed_hosts`. Non-http(s) URLs are not allowed.
pub fn host_allowed(url: &str, allowed_hosts: &[String]) -> bool {
    // A local file is not a network target.
    if url.starts_with("file://") {
        return true;
    }
    let Some((host, port)) = host_port(url) else {
        return false;
    };
    let host = host.to_ascii_lowercase();
    LOCAL_HOSTS
        .iter()
        .copied()
        .chain(allowed_hosts.iter().map(String::as_str))
        .any(|e| entry_matches(e, &host, port))
}

/// Local hosts plus `allowed_hosts`, comma separated (value of `AQK_ALLOWED_HOSTS`).
pub fn allowed_hosts_env(allowed_hosts: &[String]) -> String {
    LOCAL_HOSTS
        .iter()
        .copied()
        .chain(allowed_hosts.iter().map(String::as_str))
        .collect::<Vec<_>>()
        .join(",")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_files_are_allowed() {
        assert!(host_allowed("file:///tmp/app/index.html", &[]));
    }

    fn hosts(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn host_port_parses_urls() {
        assert_eq!(
            host_port("http://127.0.0.1:1421/x"),
            Some(("127.0.0.1".into(), 1421))
        );
        assert_eq!(
            host_port("https://example.test"),
            Some(("example.test".into(), 443))
        );
        assert_eq!(host_port("http://[::1]:8080"), Some(("::1".into(), 8080)));
        assert_eq!(host_port("ftp://x"), None);
        assert_eq!(host_port("http://:80"), None);
    }

    #[test]
    fn local_hosts_are_always_allowed() {
        for url in [
            "http://localhost:1420",
            "http://127.0.0.1:3000/a",
            "http://[::1]:8080",
            "http://app.localhost",
            "https://shop.test/x",
        ] {
            assert!(host_allowed(url, &[]), "{url}");
        }
        assert!(!host_allowed("https://example.com", &[]));
        assert!(!host_allowed("https://test", &[]));
        assert!(!host_allowed("https://evil-localhost", &[]));
        assert!(!host_allowed("https://localhost.evil.com", &[]));
        assert!(!host_allowed("ftp://localhost", &[]));
    }

    #[test]
    fn listed_hosts_match_exactly_and_case_insensitively() {
        let a = hosts(&["Staging.Example.com"]);
        assert!(host_allowed("https://staging.example.com/p", &a));
        assert!(host_allowed("https://staging.example.com:8443", &a));
        assert!(!host_allowed("https://example.com", &a));
        assert!(!host_allowed("https://x.staging.example.com", &a));
    }

    #[test]
    fn wildcards_match_subdomains_only() {
        let a = hosts(&["*.example.com"]);
        assert!(host_allowed("https://qa.example.com", &a));
        assert!(host_allowed("https://a.b.example.com", &a));
        assert!(!host_allowed("https://example.com", &a));
        assert!(!host_allowed("https://badexample.com", &a));
        assert!(!host_allowed("https://example.com.evil.io", &a));
    }

    #[test]
    fn ports_restrict_entries() {
        let a = hosts(&["qa.example.com:8443"]);
        assert!(host_allowed("https://qa.example.com:8443", &a));
        assert!(!host_allowed("https://qa.example.com", &a));
        assert!(!host_allowed("https://qa.example.com:9000", &a));
        let w = hosts(&["*.example.com:80"]);
        assert!(host_allowed("http://a.example.com", &w));
        assert!(!host_allowed("https://a.example.com", &w));
    }

    #[test]
    fn ipv6_entries() {
        let a = hosts(&["[2001:db8::1]:8080", "fd00::2"]);
        assert!(host_allowed("http://[2001:db8::1]:8080/x", &a));
        assert!(!host_allowed("http://[2001:db8::1]:9090", &a));
        assert!(host_allowed("http://[fd00::2]:5000", &a));
        assert!(!host_allowed("http://[fd00::3]", &a));
    }

    #[test]
    fn env_value_lists_local_hosts_first() {
        let v = allowed_hosts_env(&hosts(&["qa.example.com"]));
        assert_eq!(
            v,
            "localhost,127.0.0.1,::1,*.localhost,*.test,qa.example.com"
        );
    }
}
