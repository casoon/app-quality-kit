//! Domain hints per view: `knowledge` entries in `.aqk/project.yaml` map a URL path glob or a
//! Tauri window label to a hint file below `.aqk/`.

use crate::models::KnowledgeEntry;
use crate::project::AQK_DIR;
use regex::Regex;
use std::path::{Component, Path, PathBuf};

/// Whether `pattern` matches `text`. `*` and `?` stay within one `/` segment, `**` crosses them.
pub fn glob_match(pattern: &str, text: &str) -> bool {
    let mut re = String::from("^");
    let mut chars = pattern.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '*' if chars.peek() == Some(&'*') => {
                chars.next();
                re.push_str(".*");
            }
            '*' => re.push_str("[^/]*"),
            '?' => re.push_str("[^/]"),
            c => re.push_str(&regex::escape(&c.to_string())),
        }
    }
    re.push('$');
    Regex::new(&re).is_ok_and(|r| r.is_match(text))
}

/// What a target selects: a URL path (from a URL or a `/path`) or a window label.
enum Target {
    Path(String),
    Label(String),
}

fn normalize_path(path: &str) -> String {
    let trimmed = path.trim_end_matches('/');
    if trimmed.is_empty() { "/" } else { trimmed }.to_string()
}

fn parse_target(input: &str) -> Target {
    let input = input.trim();
    let rest = match input.split_once("://") {
        Some((_, rest)) => rest.find('/').map_or("/", |i| &rest[i..]),
        None => input,
    };
    if !rest.starts_with('/') {
        return Target::Label(input.to_string());
    }
    Target::Path(normalize_path(rest.split(['?', '#']).next().unwrap_or("/")))
}

/// Entries that apply to `input` (a URL, a URL path or a window label), in declared order.
/// Patterns starting with `/` match URL paths, all others match window labels.
pub fn matching_entries<'a>(entries: &'a [KnowledgeEntry], input: &str) -> Vec<&'a KnowledgeEntry> {
    let target = parse_target(input);
    entries
        .iter()
        .filter(|e| match &target {
            Target::Path(p) => {
                e.pattern.starts_with('/') && glob_match(&normalize_path(&e.pattern), p)
            }
            Target::Label(l) => !e.pattern.starts_with('/') && glob_match(&e.pattern, l),
        })
        .collect()
}

/// Absolute path of an entry's file, or `None` if it leaves `.aqk/` (absolute path or `..`).
pub fn entry_path(project_root: &Path, entry: &KnowledgeEntry) -> Option<PathBuf> {
    let rel = Path::new(&entry.file);
    rel.components()
        .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
        .then(|| project_root.join(AQK_DIR).join(rel))
}

/// Whether the entry's file exists inside `.aqk/`.
pub fn entry_file_exists(project_root: &Path, entry: &KnowledgeEntry) -> bool {
    entry_path(project_root, entry).is_some_and(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(pattern: &str, file: &str) -> KnowledgeEntry {
        KnowledgeEntry {
            pattern: pattern.into(),
            file: file.into(),
        }
    }

    fn files<'a>(entries: &'a [KnowledgeEntry], input: &str) -> Vec<&'a str> {
        matching_entries(entries, input)
            .iter()
            .map(|e| e.file.as_str())
            .collect()
    }

    #[test]
    fn globs_respect_segments() {
        assert!(glob_match("/checkout", "/checkout"));
        assert!(glob_match("/orders/*", "/orders/42"));
        assert!(!glob_match("/orders/*", "/orders/42/items"));
        assert!(glob_match("/orders/**", "/orders/42/items"));
        assert!(glob_match("/o?ders", "/orders"));
        assert!(!glob_match("/a.b", "/axb"));
    }

    #[test]
    fn urls_paths_and_labels_select_entries() {
        let entries = [
            entry("/checkout", "a.md"),
            entry("/orders/*", "b.md"),
            entry("settings", "c.md"),
        ];
        assert_eq!(
            files(&entries, "http://localhost:3000/checkout/?step=2#x"),
            ["a.md"]
        );
        assert_eq!(files(&entries, "/orders/7"), ["b.md"]);
        assert_eq!(files(&entries, "settings"), ["c.md"]);
        assert!(files(&entries, "main").is_empty());
        assert!(files(&entries, "/settings").is_empty());
        assert!(files(&entries, "http://localhost:3000").is_empty());
    }

    #[test]
    fn all_matches_in_declared_order() {
        let entries = [
            entry("/orders/**", "general.md"),
            entry("/other", "x.md"),
            entry("/orders/*", "specific.md"),
        ];
        assert_eq!(files(&entries, "/orders/5"), ["general.md", "specific.md"]);
    }

    #[test]
    fn files_stay_inside_aqk_dir() {
        let root = Path::new("/p");
        assert!(entry_path(root, &entry("/a", "knowledge/a.md")).is_some());
        assert!(entry_path(root, &entry("/a", "../secret.md")).is_none());
        assert!(entry_path(root, &entry("/a", "/etc/passwd")).is_none());
    }
}
