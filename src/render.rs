//! Pure rendering of a [`Transcript`] to on-disk formats.
//! v1 ships TXT only; SRT/VTT later need no backend change (Spec 1).

use crate::domain::Transcript;

/// Render as plain text: the transcript trimmed, with exactly one
/// trailing newline (empty transcript renders as an empty string).
pub fn render_txt(transcript: &Transcript) -> String {
    let text = transcript.text.trim();
    if text.is_empty() {
        String::new()
    } else {
        format!("{text}\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::ModelSize;

    fn tr(text: &str) -> Transcript {
        Transcript::plain(text.to_string(), ModelSize::Nano)
    }

    #[test]
    fn txt_trims_and_adds_single_newline() {
        assert_eq!(render_txt(&tr("  hello world  \n\n")), "hello world\n");
    }

    #[test]
    fn txt_empty_is_empty() {
        assert_eq!(render_txt(&tr("   ")), "");
    }

    #[test]
    fn txt_preserves_internal_line_breaks() {
        assert_eq!(render_txt(&tr("line one\nline two")), "line one\nline two\n");
    }
}
