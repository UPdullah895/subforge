//! Heuristic release-name comparison between a video and a downloaded subtitle.

const RESOLUTIONS: &[&str] = &["2160p", "1080p", "720p", "480p"];
const CODECS: &[&str] = &["x264", "x265", "h264", "h265", "hevc", "av1"];

fn file_stem(name: &str) -> &str {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    match base.rfind('.') {
        Some(index) if index > 0 => &base[..index],
        _ => base,
    }
}

fn lower_stem(name: &str) -> String {
    file_stem(name).to_ascii_lowercase()
}

fn first_token(stem: &str, candidates: &[&str]) -> Option<String> {
    stem.split(|c: char| !c.is_ascii_alphanumeric())
        .find(|token| candidates.contains(token))
        .map(str::to_string)
}

fn release_group(stem: &str) -> Option<String> {
    let index = stem.rfind('-')?;
    let group = stem[index + 1..].trim();
    (!group.is_empty()).then(|| group.to_string())
}

/// Heuristic: do the video and the subtitle file name agree on resolution, codec and group?
pub fn release_mismatch(video_name: &str, subtitle_name: &str) -> Option<String> {
    let video = lower_stem(video_name);
    let subtitle = lower_stem(subtitle_name);

    for (label, candidates) in [("resolution", RESOLUTIONS), ("codec", CODECS)] {
        let video_token = first_token(&video, candidates);
        let subtitle_token = first_token(&subtitle, candidates);
        if let (Some(a), Some(b)) = (video_token, subtitle_token) {
            if a != b {
                return Some(format!("{label}: {a} vs {b}"));
            }
        }
    }

    let video_group = release_group(&video);
    let subtitle_group = release_group(&subtitle);
    if let (Some(a), Some(b)) = (video_group, subtitle_group) {
        if a != b {
            return Some(format!("group: {a} vs {b}"));
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agreeing_names_have_no_mismatch() {
        assert_eq!(
            release_mismatch(
                "Movie.2020.1080p.BluRay.x264-GROUP.mkv",
                "Movie.2020.1080p.WEB-DL.x264-GROUP.srt",
            ),
            None
        );
        assert_eq!(
            release_mismatch(
                "Show.S01E02.720P.H265-Release.mkv",
                "show.s01e02.720p.h265-release.srt",
            ),
            None
        );
    }

    #[test]
    fn reports_resolution_then_codec_then_group_disagreement() {
        assert_eq!(
            release_mismatch(
                "Movie.2020.1080p.BluRay.x264-GROUP.mkv",
                "Movie.2020.720p.BluRay.x264-GROUP.srt",
            )
            .as_deref(),
            Some("resolution: 1080p vs 720p")
        );
        assert_eq!(
            release_mismatch(
                "Movie.2020.1080p.BluRay.x264-GROUP.mkv",
                "Movie.2020.1080p.BluRay.x265-GROUP.srt",
            )
            .as_deref(),
            Some("codec: x264 vs x265")
        );
        assert_eq!(
            release_mismatch(
                "Movie.2020.1080p.BluRay.x264-GROUP.mkv",
                "Movie.2020.1080p.BluRay.x264-OTHER.srt",
            )
            .as_deref(),
            Some("group: group vs other")
        );
        assert_eq!(
            release_mismatch(
                "Movie.2020.1080p.x264-GROUP.mkv",
                "Movie.2020.720p.x265-GROUP.srt",
            )
            .as_deref(),
            Some("resolution: 1080p vs 720p")
        );
    }

    #[test]
    fn missing_tags_are_not_a_disagreement() {
        assert_eq!(
            release_mismatch("Movie.2020.mkv", "Movie.2020.1080p.x264-GROUP.srt"),
            None
        );
        assert_eq!(
            release_mismatch("Movie.2020.mkv", "Movie.2020.srt"),
            None
        );
    }
}
