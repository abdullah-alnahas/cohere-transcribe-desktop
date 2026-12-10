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

use crate::domain::{
    ModelDescriptor, ModelSize, TranscribeError, FULL_DESCRIPTOR, NANO_DESCRIPTOR,
};

/// Files every model directory must contain to be considered complete.
pub const MODEL_FILES: [&str; 4] = [
    "config.json",
    "processor_config.json",
    "tokenizer.json",
    "model.safetensors",
];

/// Pinned expectation for one model file: exact byte size, plus SHA-256
/// where the artifact is large enough to matter (`model.safetensors`).
/// Sizes/hashes captured from the HF API (`?blobs=true`) for the pinned
/// revisions below, 2026-12-10 (Spec 2 AC5).
#[derive(Clone, Copy, Debug)]
pub struct ModelFileSpec {
    pub name: &'static str,
    pub size: u64,
    pub sha256: Option<&'static str>,
}

/// Pinned expectation for a whole model: HF revision (URLs resolve against
/// it, never the mutable `main`) and its file specs.
#[derive(Clone, Copy, Debug)]
pub struct ModelSpec {
    pub descriptor: &'static ModelDescriptor,
    pub revision: &'static str,
    pub files: &'static [ModelFileSpec],
}

const NANO_SPEC: ModelSpec = ModelSpec {
    descriptor: &NANO_DESCRIPTOR,
    revision: "5c711e69110b7a9759876fe2e1ad4d831ab7bdc8",
    files: &[
        ModelFileSpec {
            name: "config.json",
            size: 1936,
            sha256: None,
        },
        ModelFileSpec {
            name: "processor_config.json",
            size: 1187,
            sha256: None,
        },
        ModelFileSpec {
            name: "tokenizer.json",
            size: 1816684,
            sha256: None,
        },
        ModelFileSpec {
            name: "model.safetensors",
            size: 912147414,
            sha256: Some("4b59b6cec716eb988ac7e2e519293d42c5ddd6c615f58914849508f6d2bedc14"),
        },
    ],
};

const FULL_SPEC: ModelSpec = ModelSpec {
    descriptor: &FULL_DESCRIPTOR,
    revision: "48365bd792a8542f8a833ee468c261106a9dc80d",
    files: &[
        ModelFileSpec {
            name: "config.json",
            size: 1938,
            sha256: None,
        },
        ModelFileSpec {
            name: "processor_config.json",
            size: 1187,
            sha256: None,
        },
        ModelFileSpec {
            name: "tokenizer.json",
            size: 1816684,
            sha256: None,
        },
        ModelFileSpec {
            name: "model.safetensors",
            size: 4294823566,
            sha256: Some("fa297096a0ca09110b7d21c89a8987ed5e8bfbd377809221dd45f0da11319e30"),
        },
    ],
};

pub fn model_spec(size: ModelSize) -> &'static ModelSpec {
    match size {
        ModelSize::Nano => &NANO_SPEC,
        ModelSize::Full => &FULL_SPEC,
    }
}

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

    #[cfg(test)]
    pub(crate) fn with_root_and_exe_dir(cache_root: PathBuf, exe_dir: PathBuf) -> Self {
        Self {
            cache_root,
            exe_dir: Some(exe_dir),
        }
    }

    pub fn cache_root(&self) -> &Path {
        &self.cache_root
    }

    pub(crate) fn bin_dir(&self) -> PathBuf {
        self.cache_root.join("bin")
    }

    pub(crate) fn models_dir(&self) -> PathBuf {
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
            let beside = exe_dir.join(exe_name("transcribe"));
            if beside.exists() {
                return beside;
            }
        }
        self.bin_dir().join(exe_name("transcribe"))
    }

    /// Resolve the `transcribe-server` executable (Spec 21): same
    /// order as `binary_path`, ships in the same pinned zip.
    pub fn server_binary_path(&self) -> PathBuf {
        if let Ok(override_path) = std::env::var("TRANSCRIBE_SERVER_BIN") {
            if !override_path.is_empty() {
                return PathBuf::from(override_path);
            }
        }
        if let Some(exe_dir) = &self.exe_dir {
            let beside = exe_dir.join(exe_name("transcribe-server"));
            if beside.exists() {
                return beside;
            }
        }
        self.bin_dir().join(exe_name("transcribe-server"))
    }

    /// ffmpeg executable: `$FFMPEG_BIN` override, else `ffmpeg` on PATH.
    pub fn ffmpeg_path(&self) -> PathBuf {
        match std::env::var("FFMPEG_BIN") {
            Ok(v) if !v.is_empty() => PathBuf::from(v),
            _ => PathBuf::from(exe_name("ffmpeg")),
        }
    }

    /// Model file names still missing or size-mismatched in `size`'s dir.
    /// (SHA-256 of the weights is verified at download time in
    /// `download::ensure_model`, not on every readiness check.)
    pub fn missing_model_files(&self, size: ModelSize) -> Vec<String> {
        let dir = self.model_dir(size);
        model_spec(size)
            .files
            .iter()
            .filter(|spec| {
                let p = dir.join(spec.name);
                !p.is_file()
                    || std::fs::metadata(&p)
                        .map(|m| m.len() != spec.size)
                        .unwrap_or(true)
            })
            .map(|spec| spec.name.to_string())
            .collect()
    }

    #[cfg(test)]
    pub(crate) fn is_model_complete(&self, size: ModelSize) -> bool {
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

/// Executable suffix for this platform (`.exe` on Windows, empty elsewhere).
pub const EXE_SUFFIX: &str = if cfg!(windows) { ".exe" } else { "" };

/// `stem` with the platform executable suffix (`transcribe.exe` on Windows).
pub fn exe_name(stem: &str) -> String {
    format!("{stem}{EXE_SUFFIX}")
}

fn env_nonempty(name: &str) -> Option<PathBuf> {
    std::env::var(name)
        .ok()
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// Platform cache base: `$LOCALAPPDATA` (Windows), `~/Library/Caches`
/// (macOS), `$XDG_CACHE_HOME`/`~/.cache` (Linux), temp dir as last resort
/// — never a CWD-relative `.cache` (Spec 2 AC6).
fn platform_cache_base() -> PathBuf {
    if cfg!(target_os = "windows") {
        if let Some(v) = env_nonempty("LOCALAPPDATA") {
            return v;
        }
    } else if cfg!(target_os = "macos") {
        if let Some(h) = env_nonempty("HOME") {
            return h.join("Library").join("Caches");
        }
    } else {
        if let Some(v) = env_nonempty("XDG_CACHE_HOME") {
            return v;
        }
        if let Some(h) = env_nonempty("HOME") {
            return h.join(".cache");
        }
    }
    std::env::temp_dir()
}

fn cache_root_from_env() -> PathBuf {
    if let Ok(v) = std::env::var("COHERE_TRANSCRIBE_CACHE") {
        if !v.is_empty() {
            return PathBuf::from(v);
        }
    }
    platform_cache_base().join("cohere-transcribe-desktop")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(path: &Path) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b"x").unwrap();
    }

    /// Write a (sparse) file of the exact pinned size for `size`/`name`.
    fn touch_sized(store: &ModelStore, size: ModelSize, name: &str) {
        let spec = model_spec(size)
            .files
            .iter()
            .find(|f| f.name == name)
            .unwrap();
        let p = store.model_dir(size).join(name);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        let f = std::fs::File::create(&p).unwrap();
        f.set_len(spec.size).unwrap();
    }

    #[test]
    fn model_dirs_are_side_by_side() {
        let store = ModelStore::with_root(PathBuf::from("/tmp/cache"));
        assert_eq!(
            store.model_dir(ModelSize::Nano),
            PathBuf::from("/tmp/cache/models/nano")
        );
        assert_eq!(
            store.model_dir(ModelSize::Full),
            PathBuf::from("/tmp/cache/models/full")
        );
    }

    #[test]
    fn binary_falls_back_to_cache_bin() {
        let store = ModelStore::with_root(PathBuf::from("/tmp/cache"));
        assert_eq!(
            store.binary_path(),
            PathBuf::from("/tmp/cache/bin").join(exe_name("transcribe"))
        );
    }

    #[test]
    fn binary_prefers_beside_exe_when_present() {
        let tmp = tempfile::tempdir().unwrap();
        let exe_dir = tmp.path().join("app");
        touch(&exe_dir.join(exe_name("transcribe")));
        let store = ModelStore::with_root_and_exe_dir(tmp.path().join("cache"), exe_dir.clone());
        assert_eq!(store.binary_path(), exe_dir.join(exe_name("transcribe")));
    }

    #[test]
    fn exe_suffix_matches_platform() {
        if cfg!(windows) {
            assert_eq!(EXE_SUFFIX, ".exe");
            assert_eq!(exe_name("transcribe"), "transcribe.exe");
        } else {
            assert_eq!(EXE_SUFFIX, "");
            assert_eq!(exe_name("transcribe"), "transcribe");
        }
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
        // Only write two of the four files (at their pinned sizes).
        touch_sized(&store, ModelSize::Nano, "config.json");
        touch_sized(&store, ModelSize::Nano, "tokenizer.json");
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
                touch_sized(&store, size, f);
            }
            assert!(store.is_model_complete(size));
            store.check_ready(size).unwrap();
        }
    }

    #[test]
    fn wrong_size_model_file_counts_as_missing() {
        // Spec 2 AC5: non-empty is not enough anymore — a truncated or
        // corrupted download must not satisfy preflight.
        let tmp = tempfile::tempdir().unwrap();
        let store = ModelStore::with_root(tmp.path().to_path_buf());
        touch_sized(&store, ModelSize::Nano, "config.json");
        // Truncate tokenizer.json one byte short of its pinned size.
        let f = store.model_dir(ModelSize::Nano).join("tokenizer.json");
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::File::create(&f)
            .unwrap()
            .set_len(1816684 - 1)
            .unwrap();
        let missing = store.missing_model_files(ModelSize::Nano);
        assert!(
            missing.iter().any(|i| i == "tokenizer.json"),
            "missing={missing:?}"
        );
        assert!(
            !missing.iter().any(|i| i == "config.json"),
            "missing={missing:?}"
        );
    }

    #[test]
    fn manifest_matches_model_files_list() {
        for size in [ModelSize::Nano, ModelSize::Full] {
            let names: Vec<&str> = model_spec(size).files.iter().map(|f| f.name).collect();
            assert_eq!(names, MODEL_FILES.to_vec());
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
            .iter()
            .any(|i| i == "model.safetensors"));
    }
}
