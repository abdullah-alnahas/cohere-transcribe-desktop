//! Persisted user settings (Spec 18).
//!
//! Plain `key=value` lines, tolerant in both directions: unknown keys
//! are ignored and unknown values parse as "unset", so a settings file
//! from a newer/older build never breaks startup. Every field is
//! `Option` — `None` means "not set; use the built-in default".
//! Writes go to a sibling temp file that is renamed over the target
//! (the same pattern as transcript saves); all I/O failures are
//! swallowed by callers — settings are a convenience, never a reason
//! to surface an error.

use std::path::PathBuf;

use cohere_transcribe_desktop::domain::{ModelSize, TranscriptMode};

use crate::i18n::UiLang;

/// Appearance (Spec 20): light is the historical default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    #[default]
    Light,
    Dark,
}

impl Theme {
    pub fn code(self) -> &'static str {
        match self {
            Theme::Light => "light",
            Theme::Dark => "dark",
        }
    }
}

/// Transcription backend (Spec 21): CLI child process per job, or
/// the persistent `transcribe-server` HTTP backend.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Backend {
    #[default]
    Cli,
    Server,
}

impl Backend {
    pub fn code(self) -> &'static str {
        match self {
            Backend::Cli => "cli",
            Backend::Server => "server",
        }
    }
}

/// The persisted choices (Specs 18 + 20 + 21).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    pub ui_lang: Option<UiLang>,
    pub model: Option<ModelSize>,
    /// `"auto"` or a language code, mirroring the ASR dropdown.
    pub lang_code: Option<String>,
    pub mode: Option<TranscriptMode>,
    pub word_timestamps: Option<bool>,
    pub theme: Option<Theme>,
    pub backend: Option<Backend>,
}

impl Settings {
    /// Parse `key=value` lines; anything unrecognised is skipped.
    pub fn parse(text: &str) -> Self {
        let mut s = Settings::default();
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let value = value.trim();
            match key.trim() {
                "ui_lang" => {
                    s.ui_lang = match value.to_ascii_lowercase().as_str() {
                        "en" => Some(UiLang::En),
                        "ar" => Some(UiLang::Ar),
                        "tr" => Some(UiLang::Tr),
                        _ => None,
                    };
                }
                "model" => {
                    s.model = match value.to_ascii_lowercase().as_str() {
                        "nano" => Some(ModelSize::Nano),
                        "full" => Some(ModelSize::Full),
                        _ => None,
                    };
                }
                "lang" if !value.is_empty() => {
                    s.lang_code = Some(value.to_string());
                }
                "mode" => {
                    s.mode = match value.to_ascii_lowercase().as_str() {
                        "verbatim" => Some(TranscriptMode::Verbatim),
                        "clean" => Some(TranscriptMode::Clean),
                        _ => None,
                    };
                }
                "backend" => {
                    s.backend = match value.to_ascii_lowercase().as_str() {
                        "cli" => Some(Backend::Cli),
                        "server" => Some(Backend::Server),
                        _ => None,
                    };
                }
                "theme" => {
                    s.theme = match value.to_ascii_lowercase().as_str() {
                        "light" => Some(Theme::Light),
                        "dark" => Some(Theme::Dark),
                        _ => None,
                    };
                }
                "word_timestamps" => {
                    s.word_timestamps = match value {
                        "true" | "1" => Some(true),
                        "false" | "0" => Some(false),
                        _ => None,
                    };
                }
                _ => {}
            }
        }
        s
    }

    /// Render set fields as `key=value` lines (stable order).
    pub fn render(&self) -> String {
        let mut out = String::new();
        if let Some(lang) = self.ui_lang {
            out.push_str(&format!("ui_lang={}\n", lang.code()));
        }
        if let Some(model) = self.model {
            let name = match model {
                ModelSize::Nano => "nano",
                ModelSize::Full => "full",
            };
            out.push_str(&format!("model={name}\n"));
        }
        if let Some(lang) = &self.lang_code {
            out.push_str(&format!("lang={lang}\n"));
        }
        if let Some(mode) = self.mode {
            out.push_str(&format!("mode={}\n", mode.as_cli_arg()));
        }
        if let Some(wt) = self.word_timestamps {
            out.push_str(&format!("word_timestamps={wt}\n"));
        }
        if let Some(backend) = self.backend {
            out.push_str(&format!("backend={}\n", backend.code()));
        }
        if let Some(theme) = self.theme {
            out.push_str(&format!("theme={}\n", theme.code()));
        }
        out
    }

    /// Load from `path`; any failure (missing/unreadable) yields defaults.
    pub fn load(path: &std::path::Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(text) => Self::parse(&text),
            Err(_) => Self::default(),
        }
    }

    /// Save to `path` via sibling temp + rename. Failures are silent:
    /// callers must not surface them (Spec 18 AC4).
    pub fn save(&self, path: &std::path::Path) {
        let Some(parent) = path.parent() else {
            return;
        };
        if std::fs::create_dir_all(parent).is_err() {
            return;
        }
        let tmp = parent.join(format!(".settings-{}.tmp", std::process::id()));
        if std::fs::write(&tmp, self.render()).is_err() {
            return;
        }
        let _ = std::fs::rename(&tmp, path);
    }
}

/// Where settings live: `$COHERE_TRANSCRIBE_SETTINGS`, else
/// `$XDG_CONFIG_HOME/cohere-transcribe-desktop/settings.txt`, else
/// `$HOME/.config/cohere-transcribe-desktop/settings.txt` — mirroring
/// `cache_root_from_env` in `store.rs`.
pub fn settings_path() -> PathBuf {
    if let Ok(v) = std::env::var("COHERE_TRANSCRIBE_SETTINGS") {
        if !v.is_empty() {
            return PathBuf::from(v);
        }
    }
    let base = match std::env::var_os("XDG_CONFIG_HOME") {
        Some(v) if !v.is_empty() => PathBuf::from(v),
        _ => match std::env::var_os("HOME") {
            Some(v) if !v.is_empty() => PathBuf::from(v).join(".config"),
            _ => PathBuf::from(".config"),
        },
    };
    base.join("cohere-transcribe-desktop").join("settings.txt")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_preserves_all_fields() {
        let s = Settings {
            ui_lang: Some(UiLang::Ar),
            model: Some(ModelSize::Full),
            lang_code: Some("de".to_string()),
            mode: Some(TranscriptMode::Clean),
            word_timestamps: Some(true),
            theme: Some(Theme::Dark),
            backend: Some(Backend::Server),
        };
        assert_eq!(Settings::parse(&s.render()), s);
    }

    #[test]
    fn empty_and_garbage_parse_to_defaults() {
        assert_eq!(Settings::parse(""), Settings::default());
        assert_eq!(
            Settings::parse("hello\n=novalue\nfoo=\n===\n"),
            Settings::default()
        );
    }

    #[test]
    fn unknown_keys_and_values_are_unset() {
        let s = Settings::parse(
            "ui_lang=xx\nmodel=huge\nmode=fancy\nword_timestamps=maybe\ntheme=neon\nfuture_key=1\nlang=fr\n",
        );
        assert_eq!(s.ui_lang, None);
        assert_eq!(s.model, None);
        assert_eq!(s.mode, None);
        assert_eq!(s.word_timestamps, None);
        assert_eq!(s.theme, None);
        assert_eq!(s.lang_code.as_deref(), Some("fr"));
    }

    #[test]
    fn save_then_load_round_trips_through_disk() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested").join("settings.txt");
        let s = Settings {
            ui_lang: Some(UiLang::Tr),
            model: Some(ModelSize::Nano),
            lang_code: Some("auto".to_string()),
            mode: Some(TranscriptMode::Verbatim),
            word_timestamps: Some(false),
            theme: Some(Theme::Light),
            backend: Some(Backend::Cli),
        };
        s.save(&path);
        assert_eq!(Settings::load(&path), s);
        // Temp sibling must not be left behind.
        assert!(!dir
            .path()
            .join("nested")
            .join(format!(".settings-{}.tmp", std::process::id()))
            .exists());
    }

    #[test]
    fn load_missing_file_is_defaults() {
        assert_eq!(
            Settings::load(std::path::Path::new("/nonexistent/settings.txt")),
            Settings::default()
        );
    }
}
