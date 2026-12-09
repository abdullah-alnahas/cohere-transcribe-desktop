//! First-run downloads into the `ModelStore` cache (Phase 4).
//!
//! Two pinned artifacts, fetched over HTTPS into the cache only — user
//! media never leaves the machine:
//! - the upstream `transcribe` release zip (tag + SHA-256 pinned from the
//!   Phase 1 probe; verified before unpacking; contents flattened so the
//!   binary and its `libtorch/` sit side by side in `bin/`);
//! - the four model files per `ModelSize` from Hugging Face `resolve/main`.
//!
//! Downloads write to a `*.download` temp file and rename into place, so a
//! cancelled/interrupted download never satisfies the preflight check
//! (`check_ready` requires all four non-empty files).

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use sha2::{Digest, Sha256};

use crate::domain::{CancelToken, ModelSize, TranscribeError};
use crate::store::{ModelStore, MODEL_FILES};

/// Pinned upstream release (verified in the Phase 1 probe, 2026-12-10).
pub const TRANSCRIBE_RELEASE_TAG: &str = "v2.0.0";
pub const TRANSCRIBE_ZIP_NAME: &str = "transcribe-linux-x86_64.zip";
pub const TRANSCRIBE_ZIP_SHA256: &str =
    "6b42ca3894eeef6a0831e1f767883e66149f9c8370cd5c54ddaf0a1f89248927";

#[derive(Clone, Debug)]
pub enum DownloadEvent {
    Log(String),
    Done(Result<(), TranscribeError>),
}

pub type DownloadSink<'a> = &'a mut (dyn FnMut(DownloadEvent) + Send);

pub fn transcribe_zip_url() -> String {
    format!(
        "https://github.com/second-state/cohere_transcribe_rs/releases/download/{TRANSCRIBE_RELEASE_TAG}/{TRANSCRIBE_ZIP_NAME}"
    )
}

pub fn model_file_url(size: ModelSize, file: &str) -> String {
    format!(
        "https://huggingface.co/{}/resolve/main/{file}",
        size.hf_repo()
    )
}

/// Download `url` to `dest` (via a sibling temp file), honouring cancel
/// between chunks and logging progress roughly every 16 MB.
fn download_to(
    url: &str,
    dest: &Path,
    cancel: &CancelToken,
    emit: DownloadSink<'_>,
) -> Result<(), TranscribeError> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp_name = format!("{}.download", dest.file_name().unwrap_or_default().to_string_lossy());
    let tmp = dest.with_file_name(tmp_name);

    let response = ureq::get(url).call().map_err(|e| TranscribeError::DownloadFailed {
        url: url.to_string(),
        message: e.to_string(),
    })?;
    let mut reader = response.into_reader();
    let mut file = std::fs::File::create(&tmp)?;
    let mut buf = [0u8; 64 * 1024];
    let mut total: u64 = 0;
    let mut next_log_at: u64 = 16 * 1024 * 1024;
    loop {
        if cancel.is_cancelled() {
            drop(file);
            let _ = std::fs::remove_file(&tmp);
            return Err(TranscribeError::Cancelled);
        }
        let n = reader.read(&mut buf).map_err(|e| TranscribeError::DownloadFailed {
            url: url.to_string(),
            message: e.to_string(),
        })?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])?;
        total += n as u64;
        if total >= next_log_at {
            emit(DownloadEvent::Log(format!(
                "downloading {}: {} MB…",
                dest.file_name().unwrap_or_default().to_string_lossy(),
                total / (1024 * 1024)
            )));
            next_log_at += 16 * 1024 * 1024;
        }
    }
    drop(file);
    std::fs::rename(&tmp, dest)?;
    Ok(())
}

pub fn sha256_hex(path: &Path) -> Result<String, TranscribeError> {
    let bytes = std::fs::read(path)?;
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    Ok(hasher.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Install the pinned `transcribe` binary (+ bundled libtorch) if missing.
pub fn ensure_binary(
    store: &ModelStore,
    cancel: &CancelToken,
    emit: DownloadSink<'_>,
) -> Result<(), TranscribeError> {
    let bin = store.binary_path();
    if bin.is_file() {
        emit(DownloadEvent::Log(format!(
            "transcribe binary already present: {}",
            bin.display()
        )));
        return Ok(());
    }
    let target_dir: PathBuf = bin
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| store.bin_dir());
    std::fs::create_dir_all(&target_dir)?;
    let zip_path = target_dir.join(TRANSCRIBE_ZIP_NAME);
    let url = transcribe_zip_url();

    let zip_ok = zip_path.is_file() && sha256_hex(&zip_path).ok().as_deref() == Some(TRANSCRIBE_ZIP_SHA256);
    if !zip_ok {
        emit(DownloadEvent::Log(format!(
            "downloading transcribe {TRANSCRIBE_RELEASE_TAG} from GitHub…"
        )));
        download_to(&url, &zip_path, cancel, emit)?;
        let got = sha256_hex(&zip_path)?;
        if got != TRANSCRIBE_ZIP_SHA256 {
            let _ = std::fs::remove_file(&zip_path);
            return Err(TranscribeError::DownloadFailed {
                url,
                message: format!(
                    "SHA-256 mismatch (expected {TRANSCRIBE_ZIP_SHA256}, got {got}); refusing to unpack"
                ),
            });
        }
    }
    emit(DownloadEvent::Log("unpacking transcribe release…".to_string()));
    extract_zip_flatten(&zip_path, &target_dir)?;
    let _ = std::fs::remove_file(&zip_path);
    if !bin.is_file() {
        return Err(TranscribeError::InvalidOutput(format!(
            "after unpacking, binary still missing at {}",
            bin.display()
        )));
    }
    Ok(())
}

/// Extract `zip` into `target_dir`, stripping a single common top-level
/// directory (the release zip nests everything under
/// `transcribe-linux-x86_64/`). Unix permissions (executable bits) are
/// preserved. Zip-slip entries are rejected via `enclosed_name`.
pub fn extract_zip_flatten(zip_path: &Path, target_dir: &Path) -> Result<(), TranscribeError> {
    let file = std::fs::File::open(zip_path)?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|e| TranscribeError::InvalidOutput(format!("bad zip {}: {e}", zip_path.display())))?;

    // Detect a single common top-level component to strip.
    let mut tops: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for i in 0..archive.len() {
        let entry = archive
            .by_index(i)
            .map_err(|e| TranscribeError::InvalidOutput(e.to_string()))?;
        if let Some(name) = entry.enclosed_name() {
            if let Some(first) = name.components().next() {
                tops.insert(first.as_os_str().to_string_lossy().to_string());
            }
        }
    }
    let strip_top = tops.len() == 1;

    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| TranscribeError::InvalidOutput(e.to_string()))?;
        let Some(enclosed) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
            continue;
        };
        let rel: PathBuf = if strip_top {
            let mut comps = enclosed.components();
            comps.next(); // drop the common top dir
            comps.collect()
        } else {
            enclosed.clone()
        };
        if rel.as_os_str().is_empty() {
            continue;
        }
        let out_path = target_dir.join(&rel);
        if entry.is_dir() {
            std::fs::create_dir_all(&out_path)?;
            continue;
        }
        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut out = std::fs::File::create(&out_path)?;
        std::io::copy(&mut entry, &mut out)
            .map_err(|e| TranscribeError::Io(format!("unpacking {}: {e}", enclosed.display())))?;
        drop(out);
        #[cfg(unix)]
        if let Some(mode) = entry.unix_mode() {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&out_path, std::fs::Permissions::from_mode(mode));
        }
    }
    Ok(())
}

/// Download any missing model files for `size` into the cache.
pub fn ensure_model(
    store: &ModelStore,
    size: ModelSize,
    cancel: &CancelToken,
    emit: DownloadSink<'_>,
) -> Result<(), TranscribeError> {
    let dir = store.model_dir(size);
    std::fs::create_dir_all(&dir)?;
    for file in MODEL_FILES {
        let dest = dir.join(file);
        if dest.is_file() && std::fs::metadata(&dest).map(|m| m.len() > 0).unwrap_or(false) {
            continue;
        }
        let url = model_file_url(size, file);
        emit(DownloadEvent::Log(format!(
            "downloading {} ({})…",
            file,
            size.label()
        )));
        download_to(&url, &dest, cancel, emit)?;
    }
    let missing = store.missing_model_files(size);
    if !missing.is_empty() {
        return Err(TranscribeError::ModelMissing {
            dir,
            missing,
        });
    }
    Ok(())
}

/// Binary + selected model, the GUI's one-click setup.
pub fn ensure_all(
    store: &ModelStore,
    size: ModelSize,
    cancel: &CancelToken,
    emit: DownloadSink<'_>,
) -> Result<(), TranscribeError> {
    ensure_binary(store, cancel, emit)?;
    ensure_model(store, size, cancel, emit)?;
    emit(DownloadEvent::Log(format!(
        "setup complete: {} model ready",
        size.dir_name()
    )));
    Ok(())
}

/// Worker-thread entry point used by the GUI.
pub fn run_download(
    store: ModelStore,
    size: ModelSize,
    cancel: CancelToken,
    tx: Sender<DownloadEvent>,
) {
    let result = ensure_all(&store, size, &cancel, &mut |e| {
        let _ = tx.send(e);
    });
    let _ = tx.send(DownloadEvent::Done(result));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn pinned_urls_are_exact() {
        assert_eq!(
            transcribe_zip_url(),
            "https://github.com/second-state/cohere_transcribe_rs/releases/download/v2.0.0/transcribe-linux-x86_64.zip"
        );
        assert_eq!(
            model_file_url(ModelSize::Nano, "config.json"),
            "https://huggingface.co/CohereLabs/cohere-transcribe-2.0-nano/resolve/main/config.json"
        );
        assert_eq!(
            model_file_url(ModelSize::Full, "model.safetensors"),
            "https://huggingface.co/CohereLabs/cohere-transcribe-2.0/resolve/main/model.safetensors"
        );
    }

    #[test]
    fn sha256_of_known_bytes() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("abc.bin");
        std::fs::write(&p, b"abc").unwrap();
        assert_eq!(
            sha256_hex(&p).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn extract_flattens_single_top_dir_and_preserves_exec_bit() {
        let tmp = tempfile::tempdir().unwrap();
        let zip_path = tmp.path().join("release.zip");
        {
            let file = std::fs::File::create(&zip_path).unwrap();
            let mut zw = zip::ZipWriter::new(file);
            let opts = zip::write::SimpleFileOptions::default().unix_permissions(0o755);
            zw.start_file("transcribe-linux-x86_64/transcribe", opts).unwrap();
            zw.write_all(b"fake-binary").unwrap();
            zw.start_file("transcribe-linux-x86_64/libtorch/lib/libc10.so", opts)
                .unwrap();
            zw.write_all(b"fake-lib").unwrap();
            zw.finish().unwrap();
        }
        let out = tmp.path().join("bin");
        extract_zip_flatten(&zip_path, &out).unwrap();
        assert_eq!(std::fs::read(out.join("transcribe")).unwrap(), b"fake-binary");
        assert_eq!(
            std::fs::read(out.join("libtorch/lib/libc10.so")).unwrap(),
            b"fake-lib"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(out.join("transcribe")).unwrap().permissions().mode();
            assert_ne!(mode & 0o111, 0, "executable bit preserved, mode={mode:o}");
        }
    }

    #[test]
    fn ensure_all_skips_present_binary_and_complete_model() {
        // No network: pre-populate a complete cache, ensure_* must no-op.
        let tmp = tempfile::tempdir().unwrap();
        let store = ModelStore::with_root(tmp.path().join("cache"));
        std::fs::create_dir_all(store.binary_path().parent().unwrap()).unwrap();
        std::fs::write(store.binary_path(), b"bin").unwrap();
        for f in MODEL_FILES {
            let p = store.model_dir(ModelSize::Nano).join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, b"x").unwrap();
        }
        let mut logs = Vec::new();
        ensure_all(&store, ModelSize::Nano, &CancelToken::new(), &mut |e| {
            if let DownloadEvent::Log(l) = e {
                logs.push(l);
            }
        })
        .unwrap();
        assert!(logs.iter().any(|l| l.contains("already present")));
    }
}
