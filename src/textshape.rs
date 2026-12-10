//! Display shaping for Arabic-script transcript text (Spec 10).
//!
//! egui 0.29 lays out glyphs in logical order with no complex-text
//! shaping: no Arabic joining, no bidi reordering. Feeding it logical
//! Arabic therefore renders disconnected letters left-to-right.
//!
//! `shape_for_display` fixes that for display only (saved transcripts
//! stay logical): the text is split into bidi visual runs
//! (`unicode-bidi`), each RTL run is shaped with rustybuzz against the
//! embedded IBM Plex Sans Arabic face, and shaped glyphs are mapped
//! back to Unicode presentation-form characters via the font's reverse
//! cmap. egui then renders the presentation forms joined and in
//! visual (left-to-right) order, selecting Plex Sans Arabic by font
//! fallback because the Latin face has no presentation forms.
//!
//! Limitations: bracket mirroring inside RTL runs is not applied, and
//! glyphs with no cmap entry (rare ligatures) fall back to the
//! cluster's original characters in reverse order (unjoined but
//! correctly ordered).

use std::collections::HashMap;
use std::sync::OnceLock;

use unicode_bidi::BidiInfo;

/// The shaping face: full Arabic + presentation-form coverage.
pub const ARABIC_FONT_BYTES: &[u8] =
    include_bytes!("../assets/fonts/IBMPlexSansArabic-Regular.ttf");

fn is_arabic_script(c: char) -> bool {
    matches!(c,
        '\u{0600}'..='\u{06FF}'       // Arabic
        | '\u{0750}'..='\u{077F}'     // Arabic Supplement
        | '\u{08A0}'..='\u{08FF}'     // Arabic Extended-A
        | '\u{FB50}'..='\u{FDFF}'     // Arabic Presentation Forms-A
        | '\u{FE70}'..='\u{FEFF}') // Arabic Presentation Forms-B
}

/// Presentation-form codepoints win the reverse-cmap slot: they are
/// what shaped glyphs must become for egui to draw the joined forms.
fn cmap_rank(cp: u32) -> u8 {
    match cp {
        0xFE70..=0xFEFF => 0,
        0xFB50..=0xFDFF => 1,
        0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF => 2,
        _ => 3,
    }
}

/// glyph id -> preferred Unicode scalar (presentation forms first).
fn build_reverse_cmap(font: &[u8]) -> HashMap<u32, char> {
    let mut map: HashMap<u32, (u8, char)> = HashMap::new();
    let cmap = ttf_parser::Face::parse(font, 0)
        .ok()
        .and_then(|face| face.tables().cmap);
    if let Some(cmap) = cmap {
        for sub in cmap.subtables {
            if !sub.is_unicode() {
                continue;
            }
            sub.codepoints(|cp| {
                let Some(ch) = char::from_u32(cp) else { return };
                let Some(glyph) = sub.glyph_index(cp) else {
                    return;
                };
                let gid = u32::from(glyph.0);
                let rank = cmap_rank(cp);
                match map.get(&gid) {
                    Some(&(existing, _)) if existing <= rank => {}
                    _ => {
                        map.insert(gid, (rank, ch));
                    }
                }
            });
        }
    }
    map.into_iter().map(|(gid, (_, ch))| (gid, ch)).collect()
}

struct Shaper {
    face: rustybuzz::Face<'static>,
    reverse: HashMap<u32, char>,
}

fn shaper() -> &'static Shaper {
    static SHAPER: OnceLock<Shaper> = OnceLock::new();
    SHAPER.get_or_init(|| {
        let face = rustybuzz::Face::from_slice(ARABIC_FONT_BYTES, 0)
            .expect("embedded IBM Plex Sans Arabic must parse");
        let reverse = build_reverse_cmap(ARABIC_FONT_BYTES);
        Shaper { face, reverse }
    })
}

/// Shape one logical-order RTL run into a visual-order
/// presentation-form string.
fn shape_rtl_run(run: &str) -> String {
    let shaper = shaper();
    let mut buffer = rustybuzz::UnicodeBuffer::new();
    buffer.push_str(run);
    buffer.guess_segment_properties();
    buffer.set_direction(rustybuzz::Direction::RightToLeft);
    if run.chars().any(is_arabic_script) {
        buffer.set_script(rustybuzz::script::ARABIC);
    }
    let glyphs = rustybuzz::shape(&shaper.face, &[], buffer);
    let infos = glyphs.glyph_infos();
    if infos.is_empty() {
        return run.chars().rev().collect();
    }

    // Cluster byte offsets, for the unmapped-glyph fallback.
    let mut clusters: Vec<u32> = infos.iter().map(|i| i.cluster).collect();
    clusters.sort_unstable();
    clusters.dedup();
    let cluster_text = |cluster: u32| -> String {
        let start = cluster as usize;
        let end = clusters
            .iter()
            .filter(|&&c| c > cluster)
            .map(|&c| c as usize)
            .next()
            .unwrap_or(run.len());
        run.get(start..end).unwrap_or("").chars().rev().collect()
    };

    let mut out = String::with_capacity(run.len() * 2);
    for info in infos {
        match shaper.reverse.get(&info.glyph_id) {
            Some(&ch) => out.push(ch),
            None => out.push_str(&cluster_text(info.cluster)),
        }
    }
    out
}

/// Turn logical-order transcript text into a display string egui
/// renders correctly: Latin untouched, Arabic joined + visual order.
/// Pure-Latin text is returned unchanged (fast path).
pub fn shape_for_display(text: &str) -> String {
    if !text.chars().any(is_arabic_script) {
        return text.to_string();
    }
    let info = BidiInfo::new(text, None);
    let mut out = String::with_capacity(text.len() * 2);
    for para in &info.paragraphs {
        let line = para.range.clone();
        let (levels, runs) = info.visual_runs(para, line.clone());
        for run in runs {
            let segment = &text[run.clone()];
            let is_rtl = levels
                .get(run.start - line.start)
                .map(|lvl| lvl.is_rtl())
                .unwrap_or(false);
            if is_rtl {
                // Shape per line: rustybuzz has no newline glyph to
                // map back, and lines shape independently anyway.
                for (i, part) in segment.split('\n').enumerate() {
                    if i > 0 {
                        out.push('\n');
                    }
                    if !part.is_empty() {
                        out.push_str(&shape_rtl_run(part));
                    }
                }
            } else {
                out.push_str(segment);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_presentation(c: char) -> bool {
        matches!(c, '\u{FE70}'..='\u{FEFF}' | '\u{FB50}'..='\u{FDFF}')
    }

    #[test]
    fn latin_passes_through_unchanged() {
        assert_eq!(shape_for_display("Hello world 123."), "Hello world 123.");
        assert_eq!(shape_for_display(""), "");
    }

    #[test]
    fn two_letter_join_uses_initial_and_final_forms() {
        // Logical: beh (dual-joining) + alef (right-joining) — they
        // connect. Visual L->R: alef-final (FE8E), beh-initial (FE91).
        let shaped = shape_for_display("با");
        assert_eq!(shaped, "\u{FE8E}\u{FE91}", "got {shaped:?}");
    }

    #[test]
    fn arabic_word_becomes_presentation_forms_only() {
        // مرحبا (meem reh hah beh alef): every output char is a
        // presentation form, no logical Arabic scalars remain.
        let shaped = shape_for_display("مرحبا");
        assert!(!shaped.is_empty());
        assert!(
            shaped.chars().all(is_presentation),
            "non-presentation chars in {shaped:?}"
        );
        assert!(!shaped.chars().any(is_arabic_script_except_presentation));
    }

    fn is_arabic_script_except_presentation(c: char) -> bool {
        is_arabic_script(c) && !is_presentation(c)
    }

    #[test]
    fn multiword_arabic_reverses_word_order() {
        // Logical: "marhaba bi-l-'alam". Visual order: second word
        // first, first word last (its final alef stays rightmost).
        let shaped = shape_for_display("مرحبا بالعالم");
        assert!(shaped.contains(' '), "space lost: {shaped:?}");
        assert!(
            shaped.ends_with('\u{FEE3}'),
            "first logical word (meem isolated, FEE3) should end the visual string: {shaped:?}"
        );
        assert!(
            !shaped.chars().any(is_arabic_script_except_presentation),
            "logical scalars remain: {shaped:?}"
        );
    }

    #[test]
    fn shaped_chars_all_exist_in_plex_cmap() {
        // Spec 10 AC3 (headless substitute for a GUI screenshot): every
        // char the shaper emits for Arabic text must have a glyph in the
        // embedded Plex face egui falls back to — otherwise egui would
        // render that char as tofu.
        let face = ttf_parser::Face::parse(ARABIC_FONT_BYTES, 0).expect("plex parses");
        for sample in ["مرحبا بالعالم", "هذا اختبار للخط العربي"] {
            let shaped = shape_for_display(sample);
            for ch in shaped.chars() {
                if ch == ' ' {
                    continue;
                }
                assert!(
                    face.glyph_index(ch).is_some(),
                    "no glyph in Plex cmap for {ch:?} (U+{:04X}) in {shaped:?}",
                    ch as u32
                );
            }
        }
    }

    #[test]
    fn mixed_latin_arabic_keeps_latin_runs_intact() {
        let shaped = shape_for_display("abc مرحبا def");
        assert!(shaped.starts_with("abc "), "got {shaped:?}");
        assert!(shaped.ends_with(" def"), "got {shaped:?}");
    }
}
