//! `ModelStore`: the single source of truth for every runtime path —
//! the `transcribe` binary, its bundled libraries, and the Nano/Full model
//! directories cached side by side. GUI, runner, and backends never guess
//! paths; they ask the store.
//!
//! Cache layout (under the cache root):
//! ```text
//! bin/                     transcribe zip contents (binary + libtorch .so files, kept together)
//! models/nano/             cohere-transcribe-2.0-nano files
//! models/full/             cohere-transcribe-2.0 files
//! ```
//! Cache root: `$COHERE_TRANSCRIBE_CACHE`, else `$XDG_CACHE_HOME`, else
//! `~/.cache`, always + `/cohere-transcribe-desktop` unless overridden.
//!
//! Binary resolution order: `$TRANSCRIBE_BIN` (even if missing — the error
//! must name what the user configured) > beside the app executable
//! (packaged layout) > `<cache>/bin/transcribe` (downloaded layout).

use std::path::{Path, PathBuf};

use crate::domain::{ModelSize, TranscribeError};

/// Files every model directory must contain to be considered complete.
pub const MODEL_FILES: [&str; 4] = [
    "config.json",
    "processor_config.json",
    "tokenizer.json",
    "model.safetensors",
];

#[derive(Clone, Debug)]
pub struct ModelStore {
    cache_root: PathBuf,
    exe_dir: Option<PathBuf>,
}

impl ModelStore {
    /// Store from the environment (cache root) and the real executable dir.
    pub fn new() -> Self {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()));
        Self {
            cache_root: cache_root_from_env(),
            exe_dir,
        }
    }

    /// Store with an explicit cache root (tests, custom installs).
    pub fn with_root(cache_root: PathBuf) -> Self {
        Self {
            cache_root,
            exe_dir: None,
        }
    }

    pub fn with_root_and_exe_dir(cache_root: PathBuf, exe_dir: PathBuf) -> Self {
        Self {
            cache_root,
            exe_dir: Some(exe_dir),
        }
    }

    pub fn cache_root(&self) -> &Path {
        &self.cache_root
    }

    pub fn bin_dir(&self) -> PathBuf {
        self.cache_root.join("bin")
    }

    pub fn models_dir(&self) -> PathBuf {
        self.cache_root.join("models")
    }

    pub fn model_dir(&self, size: ModelSize) -> PathBuf {
        self.models_dir().join(size.dir_name())
    }

    /// Resolve the `transcribe` executable (see module docs for order).
    pub fn binary_path(&self) -> PathBuf {
        if let Ok(override_path) = std::env::var("TRANSCRIBE_BIN") {
            if !override_path.is_empty() {
                // Relative overrides are interpreted against the cwd, as-is.
                return PathBuf::from(override_path);
            }
        }
        if let Some(exe_dir) = &self.exe_dir {
            let beside = exe_dir.join("transcribe");
            if beside.exists() {
                return beside;
            }
        }
        self.bin_dir().join("transcribe")
    }

    /// Directory holding the binary's bundled runtime libraries. The CLI
    /// backend sets this as the child's `LD_LIBRARY_PATH` (child only).
    pub fn binary_lib_dir(&self) -> PathBuf {
        self.binary_path()
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| self.bin_dir())
    }

    /// ffmpeg executable: `$FFMPEG_BIN` override, else `ffmpeg` on PATH.
    pub fn ffmpeg_path(&self) -> PathBuf {
        match std::env::var("FFMPEG_BIN") {
            Ok(v) if !v.is_empty() => PathBuf::from(v),
            _ => PathBuf::from("ffmpeg"),
        }
    }

    /// Model file names still missing/non-empty-check failing in `size`'s dir.
    pub fn missing_model_files(&self, size: ModelSize) -> Vec<String> {
        let dir = self.model_dir(size);
        MODEL_FILES
            .iter()
            .filter(|name| {
                let p = dir.join(name);
                !p.is_file() || std::fs::metadata(&p).map(|m| m.len() == 0).unwrap_or(true)
            })
            .map(|s| s.to_string())
            .collect()
    }

    pub fn is_model_complete(&self, size: ModelSize) -> bool {
        self.missing_model_files(size).is_empty()
    }

    /// Preflight shared by all backends that use the cache layout: binary
    /// present, then the requested model's four files present.
    pub fn check_ready(&self, size: ModelSize) -> Result<(), TranscribeError> {
        let bin = self.binary_path();
        if !bin.is_file() {
            return Err(TranscribeError::BackendNotFound { path: bin });
        }
        let missing = self.missing_model_files(size);
        if !missing.is_empty() {
            return Err(TranscribeError::ModelMissing {
                dir: self.model_dir(size),
                missing,
            });
        }
        Ok(())
    }
}

impl Default for ModelStore {
    fn default() -> Self {
        Self::new()
    }
}

fn cache_root_from_env() -> PathBuf {
    if let Ok(v) = std::env::var("COHERE_TRANSCRIBE_CACHE") {
        if !v.is_empty() {
            return PathBuf::from(v);
        }
    }
    let base = std::env::var("XDG_CACHE_HOME")
        .ok()
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var("HOME").ok().filter(|v| !v.is_empty()).map(|h| PathBuf::from(h).join(".cache")))
        .unwrap_or_else(|| PathBuf::from(".cache"));
    base.join("cohere-transcribe-desktop")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(path: &Path) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b"x").unwrap();
    }

    #[test]
    fn model_dirs_are_side_by_side() {
        let store = ModelStore::with_root(PathBuf::from("/tmp/cache"));
        assert_eq!(store.model_dir(ModelSize::Nano), PathBuf::from("/tmp/cache/models/nano"));
        assert_eq!(store.model_dir(ModelSize::Full), PathBuf::from("/tmp/cache/models/full"));
    }

    #[test]
    fn binary_falls_back_to_cache_bin() {
        let store = ModelStore::with_root(PathBuf::from("/tmp/cache"));
        assert_eq!(store.binary_path(), PathBuf::from("/tmp/cache/bin/transcribe"));
    }

    #[test]
    fn binary_prefers_beside_exe_when_present() {
        let tmp = tempfile::tempdir().unwrap();
        let exe_dir = tmp.path().join("app");
        touch(&exe_dir.join("transcribe"));
        let store = ModelStore::with_root_and_exe_dir(tmp.path().join("cache"), exe_dir.clone());
        assert_eq!(store.binary_path(), exe_dir.join("transcribe"));
    }

    #[test]
    fn missing_binary_is_backend_not_found() {
        let tmp = tempfile::tempdir().unwrap();
        let store = ModelStore::with_root(tmp.path().to_path_buf());
        match store.check_ready(ModelSize::Nano) {
            Err(TranscribeError::BackendNotFound { path }) => {
                assert_eq!(path, tmp.path().join("bin/transcribe"));
            }
            other => panic!("expected BackendNotFound, got {:?}", other),
        }
    }

    #[test]
    fn missing_model_files_are_reported_by_name() {
        let tmp = tempfile::tempdir().unwrap();
        let store = ModelStore::with_root(tmp.path().to_path_buf());
        touch(&store.binary_path());
        // Only write two of the four files.
        touch(&store.model_dir(ModelSize::Nano).join("config.json"));
        touch(&store.model_dir(ModelSize::Nano).join("tokenizer.json"));
        match store.check_ready(ModelSize::Nano) {
            Err(TranscribeError::ModelMissing { dir, missing }) => {
                assert_eq!(dir, store.model_dir(ModelSize::Nano));
                assert_eq!(missing, vec!["processor_config.json", "model.safetensors"]);
            }
            other => panic!("expected ModelMissing, got {:?}", other),
        }
    }

    #[test]
    fn complete_model_passes_check_ready() {
        let tmp = tempfile::tempdir().unwrap();
        let store = ModelStore::with_root(tmp.path().to_path_buf());
        touch(&store.binary_path());
        for size in [ModelSize::Nano, ModelSize::Full] {
            for f in MODEL_FILES {
                touch(&store.model_dir(size).join(f));
            }
            assert!(store.is_model_complete(size));
            store.check_ready(size).unwrap();
        }
    }

    #[test]
    fn empty_model_file_counts_as_missing() {
        let tmp = tempfile::tempdir().unwrap();
        let store = ModelStore::with_root(tmp.path().to_path_buf());
        let f = store.model_dir(ModelSize::Nano).join("model.safetensors");
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(&f, b"").unwrap();
        assert!(store
            .missing_model_files(ModelSize::Nano)
            .contains(&"model.safetensors".to_string()));
    }
}
