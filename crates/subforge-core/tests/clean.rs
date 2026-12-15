//! Cleaning must not disturb anything in an ASS file except the removed events:
//! styles, `[Fonts]`, `[Graphics]`, comments and unknown sections stay.

use subforge_core::subtitle::clean::{clean, preview, CleanOptions};
use subforge_core::subtitle::{Cue, SubtitleDoc};

fn fixture(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/subtitles")
        .join(name)
}

fn dialogue_lines(text: &str) -> usize {
    text.lines()
        .filter(|l| l.starts_with("Dialogue:") || l.starts_with("Comment:"))
        .count()
}

#[test]
fn removing_an_added_credit_restores_the_original_file() {
    let mut doc = SubtitleDoc::load(&fixture("arabic_full.ass")).unwrap();
    let original = doc.to_bytes();
    let last_end = doc.cues.iter().map(|c| c.end_ms).max().unwrap_or(0);
    doc.cues
        .push(Cue::new(last_end + 1000, last_end + 4000, "ترجمة: فريق المثال"));

    let report = preview(&doc, &CleanOptions::default());
    assert_eq!(report.removed.len(), 1);

    let removed = clean(&mut doc, &CleanOptions::default());
    assert_eq!(removed.removed.len(), 1);
    // The appended cue was inserted after the last event slot, so once removed
    // the serialised file is byte-for-byte the source again.
    assert_eq!(doc.to_bytes(), original);
}

#[test]
fn removing_an_existing_event_keeps_the_rest_of_the_file_intact() {
    let mut doc = SubtitleDoc::load(&fixture("arabic_full.ass")).unwrap();
    let original = doc.to_bytes();
    let original_text = String::from_utf8(original.clone()).unwrap();
    let before = dialogue_lines(&original_text);

    // Turn cue 0 into a credit card without touching anything else.
    doc.cues[0].text = "www.example.com".to_string();
    let report = clean(&mut doc, &CleanOptions::default());
    assert_eq!(report.removed.len(), 1);
    assert_eq!(report.removed[0].index, 0);

    let text = String::from_utf8(doc.to_bytes()).unwrap();
    assert_eq!(dialogue_lines(&text), before - 1);
    assert!(!text.contains("www.example.com"));
    // Not just the last line: the following cue must still be there.
    for section in ["[Script Info]", "[V4+ Styles]", "[Fonts]", "[Graphics]", "[Events]"] {
        assert!(text.contains(section), "missing {section}");
    }
    assert_eq!(
        text.matches("Style: ").count(),
        original_text.matches("Style: ").count()
    );
}

#[test]
fn a_comment_cue_is_kept_even_when_it_looks_like_an_ad() {
    let mut doc = SubtitleDoc::load(&fixture("arabic_full.ass")).unwrap();
    let comment_index = doc.cues.iter().position(|c| c.comment).unwrap();
    doc.cues[comment_index].text = "translated by nobody".to_string();
    let report = clean(&mut doc, &CleanOptions::default());
    assert!(!report.removed.iter().any(|c| c.index == comment_index));
}

#[test]
fn ass_drawing_cues_are_ignored() {
    let mut doc = SubtitleDoc::load(&fixture("arabic_full.ass")).unwrap();
    let index = doc.cues.len();
    doc.cues.push(Cue::new(0, 1000, "{\\p1}m 0 0 l 100 0 100 100{\\p0}"));
    let report = clean(&mut doc, &CleanOptions::default());
    assert!(!report.removed.iter().any(|c| c.index == index));
}

#[test]
fn a_custom_pattern_removes_a_line_the_built_ins_miss() {
    let mut doc = SubtitleDoc::new(
        subforge_core::subtitle::Format::Srt,
        vec![
            Cue::new(0, 1000, "TEASER: next week on the show"),
            Cue::new(1000, 2000, "What happened yesterday?"),
        ],
    );
    let opts = CleanOptions {
        patterns: vec!["teaser:".to_string()],
        ..CleanOptions::default()
    };
    let report = preview(&doc, &opts);
    assert_eq!(report.removed.len(), 1);
    assert_eq!(report.removed[0].rule, "custom");
    assert_eq!(report.removed[0].index, 0);

    clean(&mut doc, &opts);
    assert_eq!(doc.cues.len(), 1);
    assert_eq!(doc.cues[0].text, "What happened yesterday?");
}

#[test]
fn a_disabled_rule_keeps_its_lines() {
    let mut doc = SubtitleDoc::new(
        subforge_core::subtitle::Format::Srt,
        vec![
            Cue::new(0, 1000, "Translated by someone"),
            Cue::new(1000, 2000, "www.example.com"),
            Cue::new(2000, 3000, "contact me: someone@example.org"),
            Cue::new(3000, 4000, "Subscribe to our channel"),
        ],
    );
    let opts = CleanOptions {
        disabled_rules: vec![
            "credit".to_string(),
            "link".to_string(),
            "email".to_string(),
        ],
        ..CleanOptions::default()
    };
    assert!(preview(&doc, &opts).removed.is_empty());

    let report = clean(&mut doc, &opts);
    assert!(report.removed.is_empty());
    assert_eq!(doc.cues.len(), 4);
}

#[test]
fn an_invalid_custom_pattern_is_skipped_without_panicking() {
    let doc = SubtitleDoc::new(
        subforge_core::subtitle::Format::Srt,
        vec![
            Cue::new(0, 1000, "SPOILER warning"),
            Cue::new(1000, 2000, "Hello"),
        ],
    );
    let opts = CleanOptions {
        patterns: vec!["[".to_string(), "spoiler".to_string()],
        ..CleanOptions::default()
    };
    let report = preview(&doc, &opts);
    assert_eq!(report.removed.len(), 1);
    assert_eq!(report.removed[0].rule, "custom");
    assert_eq!(report.removed[0].index, 0);
}

#[test]
fn disabling_custom_keeps_lines_matched_by_custom_patterns() {
    let doc = SubtitleDoc::new(
        subforge_core::subtitle::Format::Srt,
        vec![Cue::new(0, 1000, "TEASER: next week on the show")],
    );
    let opts = CleanOptions {
        patterns: vec!["teaser:".to_string()],
        disabled_rules: vec!["custom".to_string()],
        ..CleanOptions::default()
    };
    assert!(preview(&doc, &opts).removed.is_empty());
}

#[test]
fn extended_english_credit_phrases_are_removed() {
    let doc = SubtitleDoc::new(
        subforge_core::subtitle::Format::Srt,
        vec![
            Cue::new(0, 1000, "Advertise your product here"),
            Cue::new(1000, 2000, "Visit our website today"),
            Cue::new(2000, 3000, "Watch online at example"),
            Cue::new(3000, 4000, "Ordinary dialogue"),
        ],
    );
    let report = preview(&doc, &CleanOptions::default());
    assert_eq!(report.removed.len(), 3);
    assert!(report.removed.iter().all(|c| c.rule == "credit"));
}
