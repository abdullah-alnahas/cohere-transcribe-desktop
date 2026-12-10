//! Pure progress/ETA helpers shared by every GUI front-end (Specs 9/11,
//! extracted to the lib in Spec 12 so the gpui view reuses them).
//!
//! The pinned CLI backend reports no truthful percent-complete and no
//! streaming transcript, so progress is honest/coarse: stage-mapped
//! fraction plus elapsed and estimated-remaining labels. All helpers
//! here are pure and unit-tested.

use std::time::Duration;

use crate::domain::{ModelSize, Stage};

pub fn stage_label(stage: &Stage) -> String {
    match stage {
        Stage::ExtractingAudio => "Extracting audio (ffmpeg)…".to_string(),
        Stage::LoadingModel(model) => format!("Loading model ({})…", model.dir_name()),
        Stage::Transcribing => "Transcribing…".to_string(),
        Stage::Done => "Done".to_string(),
    }
}

/// Parse ffmpeg's `Duration: HH:MM:SS.cc` log line into seconds
/// (Spec 11). Returns `None` for unrelated lines and `Duration: N/A`.
pub fn parse_ffmpeg_duration(line: &str) -> Option<f64> {
    let rest = line.split("Duration: ").nth(1)?;
    let token = rest.split(|c: char| c == ',' || c.is_whitespace()).next()?;
    let mut parts = token.splitn(3, ':');
    let hours: f64 = parts.next()?.parse().ok()?;
    let minutes: f64 = parts.next()?.parse().ok()?;
    let seconds: f64 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || !(hours >= 0.0 && minutes >= 0.0 && seconds >= 0.0) {
        return None;
    }
    Some(hours * 3600.0 + minutes * 60.0 + seconds)
}

/// Expected total wall-clock seconds for a job (Spec 11): a fixed 2s
/// overhead plus duration at a conservative throughput rate per model.
pub fn expected_total_seconds(duration_secs: f64, model: ModelSize) -> f64 {
    // Deliberately pessimistic (user feedback: the first estimate
    // ran out before the job finished). The overhead covers cold
    // ffmpeg + model load + first inference; speech transcribes far
    // slower than the tone clips Spec 11 measured, so the rates aim
    // at a believable upper bound, not the typical case.
    let (overhead, rate) = match model {
        ModelSize::Nano => (10.0, 6.0),
        ModelSize::Full => (20.0, 2.5),
    };
    overhead + duration_secs / rate
}

/// Honest, coarse progress fraction (Spec 9/11): no backend here reports
/// a truthful percent, so the bar is stage-mapped and creeps inside the
/// Transcribing band — it moves, but never claims 100% before the job
/// actually completes. With a known expected total it advances linearly
/// with elapsed/expected toward (never past) 0.90; without one it keeps
/// the Spec 9 time asymptote. Monotonic within a run, always in (0, 1)
/// except Done at 1.0.
pub fn progress_fraction(stage: Option<&Stage>, elapsed: Duration, expected: Option<f64>) -> f32 {
    let t = elapsed.as_secs_f32();
    match stage {
        None => 0.05,
        Some(Stage::ExtractingAudio) => 0.10,
        Some(Stage::LoadingModel(_)) => 0.25,
        Some(Stage::Transcribing) => match expected {
            // Known duration: 0.45 at t=0, 0.675 at t=e/2, 0.90 at t>=e.
            Some(e) if e > 0.0 => {
                let ratio = (f64::from(t) / e).clamp(0.0, 1.0) as f32;
                0.45 + 0.45 * ratio
            }
            // Unknown duration: 0.45 at t=0, ~0.68 at 2 min, ~0.83 at
            // 10 min, never reaching 0.90.
            _ => 0.45 + 0.45 * (t / (t + 120.0)),
        },
        Some(Stage::Done) => 1.0,
    }
}

/// Estimated remaining time for the progress row (Spec 11). `None`
/// when no estimate is available; "Finishing…" once elapsed passes the
/// estimate; otherwise "~m:ss left (estimate)".
pub fn format_remaining(elapsed: Duration, expected: Option<f64>) -> Option<String> {
    let expected = expected?;
    let elapsed_secs = elapsed.as_secs_f64();
    if elapsed_secs >= expected {
        return Some("Finishing…".to_string());
    }
    let remaining_secs = (expected - elapsed_secs).ceil() as u64;
    Some(format!(
        "~{}:{:02} left (estimate)",
        remaining_secs / 60,
        remaining_secs % 60
    ))
}

/// `"0:12"` / `"12s"` style elapsed label for the progress row.
pub fn format_elapsed(elapsed: Duration) -> String {
    let secs = elapsed.as_secs();
    if secs < 60 {
        format!("{secs}s elapsed")
    } else {
        format!("{}:{:02} elapsed", secs / 60, secs % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_fraction_is_monotonic_and_honest() {
        // Spec 9: no fake 100% before completion; stages advance in order;
        // the Transcribing band creeps but stays below 0.90.
        let extract = progress_fraction(Some(&Stage::ExtractingAudio), Duration::ZERO, None);
        let load = progress_fraction(
            Some(&Stage::LoadingModel(ModelSize::Nano)),
            Duration::ZERO,
            None,
        );
        let transcribe_early = progress_fraction(Some(&Stage::Transcribing), Duration::ZERO, None);
        let transcribe_late =
            progress_fraction(Some(&Stage::Transcribing), Duration::from_secs(600), None);
        let done = progress_fraction(Some(&Stage::Done), Duration::ZERO, None);
        assert!(extract < load && load < transcribe_early, "stage order");
        assert!(transcribe_early < transcribe_late, "creeps over time");
        assert!(
            transcribe_late < 0.90,
            "never claims near-done: {transcribe_late}"
        );
        assert_eq!(done, 1.0);
        for f in [extract, load, transcribe_early, transcribe_late] {
            assert!(f > 0.0 && f < 1.0, "in (0,1): {f}");
        }
    }

    #[test]
    fn parse_ffmpeg_duration_handles_real_and_unrelated_lines() {
        // Spec 11 AC2: real ffmpeg header line, bare line, non-duration
        // lines, and the N/A placeholder.
        let with_prefix =
            parse_ffmpeg_duration("  Duration: 01:23:45.67, start: 0.000000").unwrap();
        assert!((with_prefix - 5025.67).abs() < 0.001, "{with_prefix}");
        assert_eq!(parse_ffmpeg_duration("Duration: 00:00:07.50"), Some(7.5));
        assert_eq!(parse_ffmpeg_duration("Stream #0:0: Audio: aac"), None);
        assert_eq!(parse_ffmpeg_duration("Duration: N/A"), None);
        assert_eq!(parse_ffmpeg_duration(""), None);
        assert_eq!(parse_ffmpeg_duration("Duration: abc"), None);
    }

    #[test]
    fn expected_total_seconds_uses_model_rates() {
        // Pessimistic overhead + duration/rate (Nano 10s + 6x,
        // Full 20s + 2.5x): the estimate must outlast the real run.
        assert!((expected_total_seconds(150.0, ModelSize::Nano) - 35.0).abs() < 0.001);
        assert!((expected_total_seconds(8.0, ModelSize::Full) - 23.2).abs() < 0.001);
        assert!((expected_total_seconds(0.0, ModelSize::Nano) - 10.0).abs() < 0.001);
    }

    #[test]
    fn known_duration_progress_beats_unknown_and_caps_at_ninety() {
        // Spec 11 AC2: with a known expected total the bar tracks
        // elapsed/expected; it is ahead of the unknown-duration creep
        // at the same elapsed time and never exceeds the 0.90 cap
        // before Done (1.0 is reserved for completion).
        let expected = 100.0;
        let half = Duration::from_secs_f64(expected / 2.0);
        let known = progress_fraction(Some(&Stage::Transcribing), half, Some(expected));
        assert!((f64::from(known) - 0.675).abs() < 0.001, "{known}");
        let unknown = progress_fraction(Some(&Stage::Transcribing), half, None);
        assert!(
            known > unknown,
            "known {known} should be ahead of unknown {unknown}"
        );
        for elapsed in [
            Duration::ZERO,
            half,
            Duration::from_secs_f64(expected - 1.0),
            Duration::from_secs_f64(expected),
            Duration::from_secs_f64(expected * 10.0),
        ] {
            let f = progress_fraction(Some(&Stage::Transcribing), elapsed, Some(expected));
            assert!(f <= 0.90, "capped at 0.90 before Done: {f} at {elapsed:?}");
            assert!(f > 0.0 && f < 1.0, "in (0,1): {f}");
        }
        // Before the estimate runs out it is strictly below the cap…
        let just_before = progress_fraction(
            Some(&Stage::Transcribing),
            Duration::from_secs_f64(expected - 1.0),
            Some(expected),
        );
        assert!(just_before < 0.90, "{just_before}");
        // …and other stages ignore `expected` entirely.
        assert_eq!(
            progress_fraction(Some(&Stage::Done), half, Some(expected)),
            1.0
        );
        assert_eq!(
            progress_fraction(Some(&Stage::ExtractingAudio), half, Some(expected)),
            progress_fraction(Some(&Stage::ExtractingAudio), half, None)
        );
    }

    #[test]
    fn format_remaining_covers_unknown_running_and_finishing() {
        // Spec 11 AC1: no estimate → no label; running → "~m:ss left
        // (estimate)"; past the estimate → "Finishing…", never a fake 0.
        assert_eq!(format_remaining(Duration::from_secs(10), None), None);
        assert_eq!(
            format_remaining(Duration::ZERO, Some(80.0)).as_deref(),
            Some("~1:20 left (estimate)")
        );
        assert_eq!(
            format_remaining(Duration::from_secs(20), Some(80.0)).as_deref(),
            Some("~1:00 left (estimate)")
        );
        assert_eq!(
            format_remaining(Duration::from_secs(80), Some(80.0)).as_deref(),
            Some("Finishing…")
        );
        assert_eq!(
            format_remaining(Duration::from_secs(600), Some(80.0)).as_deref(),
            Some("Finishing…")
        );
    }

    #[test]
    fn elapsed_label_formats_seconds_and_minutes() {
        assert_eq!(format_elapsed(Duration::from_secs(0)), "0s elapsed");
        assert_eq!(format_elapsed(Duration::from_secs(45)), "45s elapsed");
        assert_eq!(format_elapsed(Duration::from_secs(65)), "1:05 elapsed");
        assert_eq!(format_elapsed(Duration::from_secs(600)), "10:00 elapsed");
    }
}
