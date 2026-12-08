//! Glossary files: a small, user-owned TSV table of source → replacement
//! terms. The editor can apply it to cues; translation passes the same file to
//! the backend so generated lines are corrected before they are written.

use std::path::Path;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GlossaryEntry {
    pub source: String,
    pub target: String,
}

fn parse_line(line: &str) -> Option<GlossaryEntry> {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return None;
    }
    let (source, target) = trimmed.split_once('\t').or_else(|| trimmed.split_once(','))?;
    let source = source.trim();
    let target = target.trim();
    if source.is_empty() {
        return None;
    }
    // Accept a header written by a spreadsheet: source,target.
    if source.eq_ignore_ascii_case("source")
        && (target.eq_ignore_ascii_case("target")
            || target.eq_ignore_ascii_case("replacement"))
    {
        return None;
    }
    Some(GlossaryEntry {
        source: source.to_string(),
        target: target.to_string(),
    })
}

pub fn read_entries(path: &Path) -> Result<Vec<GlossaryEntry>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("could not read glossary: {e}"))?;
    let entries: Vec<GlossaryEntry> = text.lines().filter_map(parse_line).collect();
    Ok(entries)
}

#[tauri::command]
pub async fn glossary_read(path: String) -> Result<Vec<GlossaryEntry>, String> {
    tokio::task::spawn_blocking(move || read_entries(Path::new(&path)))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn glossary_write(path: String, entries: Vec<GlossaryEntry>) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let path = Path::new(&path);
        let body = entries
            .iter()
            .filter(|entry| !entry.source.trim().is_empty())
            .map(|entry| format!("{}\t{}", entry.source.trim(), entry.target.trim()))
            .collect::<Vec<_>>()
            .join("\n");
        let body = if body.is_empty() { body } else { format!("{body}\n") };
        std::fs::write(path, body).map_err(|e| format!("could not write glossary: {e}"))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Apply every entry to one line. Used by the translation worker after the
/// engine returns a batch; the frontend has the same replacement for editor
/// cues.
pub fn apply_entries(text: &str, entries: &[GlossaryEntry]) -> String {
    let mut out = text.to_string();
    for entry in entries {
        if entry.source.is_empty() {
            continue;
        }
        out = out.replace(&entry.source, &entry.target);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tsv_and_ignores_headers_and_comments() {
        let entries = [
            "source\ttarget",
            "# comment",
            "Lord\tالحاكم",
            "رب,الرب",
        ]
        .iter()
        .filter_map(|line| parse_line(line))
        .collect::<Vec<_>>();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].target, "الحاكم");
        assert_eq!(entries[1].source, "رب");
    }

    #[test]
    fn replaces_every_occurrence() {
        let entries = vec![GlossaryEntry {
            source: "الرب".into(),
            target: "الحاكم".into(),
        }];
        assert_eq!(
            apply_entries("الرب رحيم، الرب قوي", &entries),
            "الحاكم رحيم، الحاكم قوي"
        );
    }
}
