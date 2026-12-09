//! First-run downloads into the `ModelStore` cache (Phase 4).
//!
//! Two pinned artifacts, fetched over HTTPS into the cache only — user
//! media never leaves the machine:
//! - the upstream `transcribe` release zip (tag + SHA-256 pinned from the
//!   Phase 1 probe; verified before unpacking; unpacked into a staging
//!   directory and promoted atomically, so an interrupted install never
//!   wedges the cache — Spec 2 AC4);
//! - the four model files per `ModelSize` from Hugging Face at a pinned
//!   revision, size-checked (and SHA-256-checked for the weights) against
//!   `store::model_spec` manifests (Spec 2 AC5).
//!
//! Downloads write to a `*.download` temp file and rename into place, so a
//! cancelled/interrupted download never satisfies the preflight check.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use sha2::{Digest, Sha256};

use crate::childproc::probe_ok;
use crate::domain::{CancelToken, ModelSize, TranscribeError};
use crate::store::{model_spec, ModelFileSpec, ModelStore};

/// Written into `bin/` after a verified transactional install. Its absence
/// on an older (Spec 1) install is healed by the probe fast-path.
pub const COMPLETE_SENTINEL: &str = ".complete";

/// Pinned upstream release (verified in the Phase 1 probe, 2026-12-10).
pub const TRANSCRIBE_RELEASE_TAG: &str = "v2.0.0";

/// One published upstream release asset: zip name + SHA-256 (from the
/// GitHub release digests, re-verified for linux-x86_64 in the probe).
#[derive(Clone, Copy, Debug)]
pub struct ReleaseArtifact {
    pub zip_name: &'static str,
    pub sha256: &'static str,
}

const ARTIFACT_LINUX_X86_64: ReleaseArtifact = ReleaseArtifact {
    zip_name: "transcribe-linux-x86_64.zip",
    sha256: "6b42ca3894eeef6a0831e1f767883e66149f9c8370cd5c54ddaf0a1f89248927",
};
const ARTIFACT_LINUX_AARCH64: ReleaseArtifact = ReleaseArtifact {
    zip_name: "transcribe-linux-aarch64.zip",
    sha256: "dddd5056e8d91dabf21a12e99c5c6c751c41c0944049bff7fb01ed4e8b062a8a",
};
const ARTIFACT_MACOS_AARCH64: ReleaseArtifact = ReleaseArtifact {
    zip_name: "transcribe-macos-aarch64.zip",
    sha256: "bfdb772a0c3eded878ea22bdd39fe885ea4047cd64e5876300e1f1c95138993d",
};

/// Artifacts upstream actually publishes for `v2.0.0`. There is no Windows
/// or Intel-Mac build — those targets fail clearly instead of downloading
/// a foreign binary (Spec 2 AC6; Windows is blocked upstream, not by us).
pub(crate) fn release_artifact_for(os: &str, arch: &str) -> Option<&'static ReleaseArtifact> {
    match (os, arch) {
        ("linux", "x86_64") => Some(&ARTIFACT_LINUX_X86_64),
        ("linux", "aarch64") => Some(&ARTIFACT_LINUX_AARCH64),
        ("macos", "aarch64") => Some(&ARTIFACT_MACOS_AARCH64),
        _ => None,
    }
}

pub fn release_artifact() -> Result<&'static ReleaseArtifact, TranscribeError> {
    release_artifact_for(std::env::consts::OS, std::env::consts::ARCH).ok_or_else(|| {
        TranscribeError::DownloadFailed {
            url: format!(
                "https://github.com/second-state/cohere_transcribe_rs/releases/tag/{TRANSCRIBE_RELEASE_TAG}"
            ),
            message: format!(
                "no transcribe binary published for {}-{} (upstream v2.0.0 ships linux-x86_64, linux-aarch64, macos-aarch64 only)",
                std::env::consts::OS,
                std::env::consts::ARCH
            ),
        }
    })
}

#[derive(Clone, Debug)]
pub enum DownloadEvent {
    Log(String),
    Done(Result<(), TranscribeError>),
}

pub type DownloadSink<'a> = &'a mut (dyn FnMut(DownloadEvent) + Send);

pub(crate) fn transcribe_zip_url() -> String {
    let zip_name = release_artifact_for(std::env::consts::OS, std::env::consts::ARCH)
        .map(|a| a.zip_name)
        .unwrap_or("transcribe-linux-x86_64.zip");
    format!(
        "https://github.com/second-state/cohere_transcribe_rs/releases/download/{TRANSCRIBE_RELEASE_TAG}/{zip_name}"
    )
}

pub fn model_file_url(size: ModelSize, file: &str) -> String {
    // Pinned revision, never the mutable `main` (Spec 2 AC5).
    let spec = model_spec(size);
    format!(
        "https://huggingface.co/{}/resolve/{}/{file}",
        spec.descriptor.hf_repo, spec.revision
    )
}

/// Download `url` to `dest` (via a sibling temp file), honouring cancel
/// between chunks and logging progress (MB and % when Content-Length is
/// known) roughly every 16 MB. Connect/read timeouts bound a stalled server.
fn download_to(
    url: &str,
    dest: &Path,
    cancel: &CancelToken,
    emit: DownloadSink<'_>,
) -> Result<(), TranscribeError> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp_name = format!(
        "{}.download",
        dest.file_name().unwrap_or_default().to_string_lossy()
    );
    let tmp = dest.with_file_name(tmp_name);

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(30))
        .timeout_read(std::time::Duration::from_secs(120))
        .build();
    let response = agent
        .get(url)
        .call()
        .map_err(|e| TranscribeError::DownloadFailed {
            url: url.to_string(),
            message: e.to_string(),
        })?;
    let content_length: Option<u64> = response
        .header("Content-Length")
        .and_then(|v| v.parse().ok());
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
        let n = reader
            .read(&mut buf)
            .map_err(|e| TranscribeError::DownloadFailed {
                url: url.to_string(),
                message: e.to_string(),
            })?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])?;
        total += n as u64;
        if total >= next_log_at {
            let name = dest.file_name().unwrap_or_default().to_string_lossy();
            match content_length {
                Some(len) if len > 0 => {
                    let pct = total * 100 / len;
                    emit(DownloadEvent::Log(format!(
                        "downloading {name}: {} MB ({pct}%)…",
                        total / (1024 * 1024)
                    )));
                }
                _ => {
                    emit(DownloadEvent::Log(format!(
                        "downloading {name}: {} MB…",
                        total / (1024 * 1024)
                    )));
                }
            }
            next_log_at += 16 * 1024 * 1024;
        }
    }
    drop(file);
    rename_replace(&tmp, dest)?;
    Ok(())
}

/// Rename `src` onto `dest`, replacing an existing destination file.
/// Windows refuses rename-over-existing for files; remove first there.
pub fn rename_replace(src: &Path, dest: &Path) -> Result<(), TranscribeError> {
    match std::fs::rename(src, dest) {
        Ok(()) => Ok(()),
        Err(_) if dest.exists() => {
            let _ = std::fs::remove_file(dest);
            std::fs::rename(src, dest).map_err(TranscribeError::from)
        }
        Err(e) => Err(TranscribeError::from(e)),
    }
}

/// Streaming SHA-256 (never whole-file in RAM — the zip is 132 MB and the
/// Full weights 4.3 GB).
pub fn sha256_hex(path: &Path) -> Result<String, TranscribeError> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

/// Verify `path` against a pinned file spec: exact size, plus SHA-256 when
/// the spec carries one. `what` identifies the artifact in errors.
fn verify_pinned(path: &Path, spec: &ModelFileSpec, what: &str) -> Result<(), TranscribeError> {
    let len = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    if len != spec.size {
        return Err(TranscribeError::DownloadFailed {
            url: what.to_string(),
            message: format!(
                "size mismatch for {}: expected {} bytes, got {len}",
                spec.name, spec.size
            ),
        });
    }
    if let Some(expected) = spec.sha256 {
        let got = sha256_hex(path)?;
        if got != expected {
            return Err(TranscribeError::DownloadFailed {
                url: what.to_string(),
                message: format!(
                    "SHA-256 mismatch for {} (expected {expected}, got {got})",
                    spec.name
                ),
            });
        }
    }
    Ok(())
}

fn file_matches_spec(path: &Path, spec: &ModelFileSpec) -> bool {
    if !path.is_file() {
        return false;
    }
    if std::fs::metadata(path)
        .map(|m| m.len() != spec.size)
        .unwrap_or(true)
    {
        return false;
    }
    match spec.sha256 {
        Some(expected) => sha256_hex(path).ok().as_deref() == Some(expected),
        None => true,
    }
}

/// Install the pinned `transcribe` binary (+ bundled libtorch) if missing
/// or corrupt. Transactional (Spec 2 AC4): the zip is verified, unpacked
/// into a staging sibling dir, sentinel-stamped, then swapped into place —
/// the previous install is only replaced once the new one is complete, and
/// restored if the swap fails. An existing binary that fails its `--help`
/// probe is treated as corrupt and reinstalled (the UI repair path).
pub fn ensure_binary(
    store: &ModelStore,
    cancel: &CancelToken,
    emit: DownloadSink<'_>,
) -> Result<(), TranscribeError> {
    let bin = store.binary_path();
    let target_dir: PathBuf = bin
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| store.bin_dir());

    if bin.is_file()
        && probe_ok(
            &bin,
            &[std::ffi::OsString::from("--help")],
            std::time::Duration::from_secs(10),
        )
    {
        emit(DownloadEvent::Log(format!(
            "transcribe binary already present: {}",
            bin.display()
        )));
        // Heal Spec 1 installs that predate the sentinel.
        let sentinel = target_dir.join(COMPLETE_SENTINEL);
        if !sentinel.is_file() {
            let stamp = release_artifact_for(std::env::consts::OS, std::env::consts::ARCH)
                .map(|a| a.sha256)
                .unwrap_or("manual");
            let _ = std::fs::write(&sentinel, stamp);
        }
        return Ok(());
    }
    if bin.is_file() {
        emit(DownloadEvent::Log(
            "existing transcribe binary failed its probe — reinstalling…".to_string(),
        ));
    }

    // From here on we need a published artifact; fail clearly on platforms
    // upstream does not build for (no Windows / Intel-Mac binary exists).
    let artifact = release_artifact()?;

    let parent_dir: PathBuf = target_dir
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| store.cache_root().to_path_buf());
    std::fs::create_dir_all(&parent_dir)?;
    let downloads_dir = parent_dir.join("downloads");
    let zip_path = downloads_dir.join(artifact.zip_name);
    let url = transcribe_zip_url();

    let zip_ok =
        zip_path.is_file() && sha256_hex(&zip_path).ok().as_deref() == Some(artifact.sha256);
    if !zip_ok {
        emit(DownloadEvent::Log(format!(
            "downloading transcribe {TRANSCRIBE_RELEASE_TAG} from GitHub…"
        )));
        download_to(&url, &zip_path, cancel, emit)?;
        let got = sha256_hex(&zip_path)?;
        if got != artifact.sha256 {
            let _ = std::fs::remove_file(&zip_path);
            return Err(TranscribeError::DownloadFailed {
                url,
                message: format!(
                    "SHA-256 mismatch (expected {}, got {got}); refusing to unpack",
                    artifact.sha256
                ),
            });
        }
    }

    let pid = std::process::id();
    let staging = parent_dir.join(format!(".bin-staging-{pid}"));
    let backup = parent_dir.join(format!(".bin-old-{pid}"));
    let _ = std::fs::remove_dir_all(&staging);
    let _ = std::fs::remove_dir_all(&backup);
    std::fs::create_dir_all(&staging)?;

    let unpack = (|| -> Result<PathBuf, TranscribeError> {
        emit(DownloadEvent::Log(
            "unpacking transcribe release…".to_string(),
        ));
        extract_zip_flatten(&zip_path, &staging)?;
        let staged_bin_name = bin
            .file_name()
            .map(|n| n.to_os_string())
            .unwrap_or_else(|| "transcribe".into());
        if !staging.join(&staged_bin_name).is_file() {
            return Err(TranscribeError::InvalidOutput(format!(
                "after unpacking, binary still missing at {}",
                staging.join(&staged_bin_name).display()
            )));
        }
        std::fs::write(staging.join(COMPLETE_SENTINEL), artifact.sha256)?;
        Ok(staged_bin_name.into())
    })();
    if let Err(e) = unpack {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(e);
    }

    // Promote: move old install aside, staging in, drop old. Restore on failure.
    let had_old = target_dir.is_dir();
    if had_old {
        std::fs::rename(&target_dir, &backup)?;
    }
    match std::fs::rename(&staging, &target_dir) {
        Ok(()) => {
            if had_old {
                let _ = std::fs::remove_dir_all(&backup);
            }
        }
        Err(e) => {
            if had_old {
                let _ = std::fs::rename(&backup, &target_dir);
            }
            let _ = std::fs::remove_dir_all(&staging);
            return Err(TranscribeError::Io(format!(
                "installing unpacked binary into {}: {e}",
                target_dir.display()
            )));
        }
    }
    if !bin.is_file() {
        return Err(TranscribeError::InvalidOutput(format!(
            "after install, binary still missing at {}",
            bin.display()
        )));
    }
    emit(DownloadEvent::Log(format!(
        "transcribe binary installed: {}",
        bin.display()
    )));
    Ok(())
}

/// Extract `zip` into `target_dir`, stripping a single common top-level
/// directory (the release zip nests everything under
/// `transcribe-linux-x86_64/`). Unix permissions (executable bits) are
/// preserved. Zip-slip entries are rejected via `enclosed_name`.
pub fn extract_zip_flatten(zip_path: &Path, target_dir: &Path) -> Result<(), TranscribeError> {
    let file = std::fs::File::open(zip_path)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| {
        TranscribeError::InvalidOutput(format!("bad zip {}: {e}", zip_path.display()))
    })?;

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
        // Reconstruct symlinks (libtorch ships some) on Unix.
        #[cfg(unix)]
        if entry.unix_mode().map(|m| m & 0o170000) == Some(0o120000) {
            use std::io::Read as _;
            let mut target = String::new();
            entry.read_to_string(&mut target).map_err(|e| {
                TranscribeError::Io(format!("reading symlink {}: {e}", enclosed.display()))
            })?;
            let _ = std::fs::remove_file(&out_path);
            std::os::unix::fs::symlink(&target, &out_path).map_err(|e| {
                TranscribeError::Io(format!("creating symlink {}: {e}", enclosed.display()))
            })?;
            continue;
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

/// Download any missing/mismatched model files for `size` into the cache.
/// Each file is checked against its pinned spec (exact size; SHA-256 for
/// the weights) and re-downloaded on mismatch, then verified again after
/// download (Spec 2 AC5).
pub fn ensure_model(
    store: &ModelStore,
    size: ModelSize,
    cancel: &CancelToken,
    emit: DownloadSink<'_>,
) -> Result<(), TranscribeError> {
    let dir = store.model_dir(size);
    std::fs::create_dir_all(&dir)?;
    for spec in model_spec(size).files {
        let dest = dir.join(spec.name);
        if file_matches_spec(&dest, spec) {
            continue;
        }
        let url = model_file_url(size, spec.name);
        emit(DownloadEvent::Log(format!(
            "downloading {} ({})…",
            spec.name,
            size.label()
        )));
        download_to(&url, &dest, cancel, emit)?;
        if let Err(e) = verify_pinned(&dest, spec, &url) {
            let _ = std::fs::remove_file(&dest);
            return Err(e);
        }
    }
    let missing = store.missing_model_files(size);
    if !missing.is_empty() {
        return Err(TranscribeError::ModelMissing { dir, missing });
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
    fn artifact_table_matches_upstream_v2_0_0_assets() {
        let linux_x86 = release_artifact_for("linux", "x86_64").unwrap();
        assert_eq!(linux_x86.zip_name, "transcribe-linux-x86_64.zip");
        assert_eq!(
            linux_x86.sha256,
            "6b42ca3894eeef6a0831e1f767883e66149f9c8370cd5c54ddaf0a1f89248927"
        );
        assert_eq!(
            release_artifact_for("linux", "aarch64").unwrap().sha256,
            "dddd5056e8d91dabf21a12e99c5c6c751c41c0944049bff7fb01ed4e8b062a8a"
        );
        assert_eq!(
            release_artifact_for("macos", "aarch64").unwrap().zip_name,
            "transcribe-macos-aarch64.zip"
        );
        // No Windows or Intel-Mac builds exist upstream (Spec 2 AC6).
        assert!(release_artifact_for("windows", "x86_64").is_none());
        assert!(release_artifact_for("macos", "x86_64").is_none());
    }

    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    #[test]
    fn pinned_zip_url_is_exact_on_linux_x86_64() {
        assert_eq!(
            transcribe_zip_url(),
            "https://github.com/second-state/cohere_transcribe_rs/releases/download/v2.0.0/transcribe-linux-x86_64.zip"
        );
    }

    #[test]
    fn pinned_urls_are_exact() {
        assert_eq!(
            model_file_url(ModelSize::Nano, "config.json"),
            "https://huggingface.co/CohereLabs/cohere-transcribe-2.0-nano/resolve/5c711e69110b7a9759876fe2e1ad4d831ab7bdc8/config.json"
        );
        assert_eq!(
            model_file_url(ModelSize::Full, "model.safetensors"),
            "https://huggingface.co/CohereLabs/cohere-transcribe-2.0/resolve/48365bd792a8542f8a833ee468c261106a9dc80d/model.safetensors"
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
            zw.start_file("transcribe-linux-x86_64/transcribe", opts)
                .unwrap();
            zw.write_all(b"fake-binary").unwrap();
            zw.start_file("transcribe-linux-x86_64/libtorch/lib/libc10.so", opts)
                .unwrap();
            zw.write_all(b"fake-lib").unwrap();
            zw.finish().unwrap();
        }
        let out = tmp.path().join("bin");
        extract_zip_flatten(&zip_path, &out).unwrap();
        assert_eq!(
            std::fs::read(out.join("transcribe")).unwrap(),
            b"fake-binary"
        );
        assert_eq!(
            std::fs::read(out.join("libtorch/lib/libc10.so")).unwrap(),
            b"fake-lib"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(out.join("transcribe"))
                .unwrap()
                .permissions()
                .mode();
            assert_ne!(mode & 0o111, 0, "executable bit preserved, mode={mode:o}");
        }
    }

    #[cfg(unix)]
    fn write_probe_ok_script(path: &Path) {
        use std::os::unix::fs::PermissionsExt;
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b"#!/bin/sh\nexit 0\n").unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn ensure_binary_skips_probe_ok_existing_binary() {
        // No network: a present binary that answers `--help` with exit 0 is
        // left alone (and the sentinel healed).
        let tmp = tempfile::tempdir().unwrap();
        let store = ModelStore::with_root(tmp.path().join("cache"));
        write_probe_ok_script(&store.binary_path());
        let mut logs = Vec::new();
        ensure_binary(&store, &CancelToken::new(), &mut |e| {
            if let DownloadEvent::Log(l) = e {
                logs.push(l);
            }
        })
        .unwrap();
        assert!(logs.iter().any(|l| l.contains("already present")));
        assert!(store.bin_dir().join(COMPLETE_SENTINEL).is_file());
    }

    #[test]
    fn verify_pinned_rejects_size_and_sha_mismatch() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("model.safetensors");
        std::fs::write(&p, b"abc").unwrap();
        let spec = ModelFileSpec {
            name: "model.safetensors",
            size: 912147414,
            sha256: Some("4b59b6cec716eb988ac7e2e519293d42c5ddd6c615f58914849508f6d2bedc14"),
        };
        let err = verify_pinned(&p, &spec, "test-url").unwrap_err();
        assert!(
            matches!(err, TranscribeError::DownloadFailed { .. }),
            "got {err:?}"
        );
        // Right size, wrong hash still fails.
        let spec2 = ModelFileSpec {
            name: "model.safetensors",
            size: 3,
            sha256: Some(Box::leak("0".repeat(64).into_boxed_str())),
        };
        assert!(verify_pinned(&p, &spec2, "test-url").is_err());
        // Right size + right hash passes.
        let good = ModelFileSpec {
            name: "model.safetensors",
            size: 3,
            sha256: Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"),
        };
        verify_pinned(&p, &good, "test-url").unwrap();
        assert!(file_matches_spec(&p, &good));
        assert!(!file_matches_spec(&p, &spec2));
    }

    #[test]
    fn extract_rejects_zip_slip_entries() {
        let tmp = tempfile::tempdir().unwrap();
        let zip_path = tmp.path().join("evil.zip");
        {
            let file = std::fs::File::create(&zip_path).unwrap();
            let mut zw = zip::ZipWriter::new(file);
            let opts = zip::write::SimpleFileOptions::default();
            zw.start_file("pkg/transcribe", opts).unwrap();
            zw.write_all(b"bin").unwrap();
            zw.start_file("../evil.txt", opts).unwrap();
            zw.write_all(b"evil").unwrap();
            zw.finish().unwrap();
        }
        let out = tmp.path().join("bin");
        extract_zip_flatten(&zip_path, &out).unwrap();
        assert!(out.join("transcribe").is_file());
        assert!(
            !tmp.path().join("evil.txt").exists(),
            "zip-slip escaped the target dir"
        );
    }

    #[test]
    fn rename_replace_overwrites_existing_destination() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("a.tmp");
        let dest = tmp.path().join("final.bin");
        std::fs::write(&dest, b"old").unwrap();
        std::fs::write(&src, b"new").unwrap();
        rename_replace(&src, &dest).unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), b"new");
        assert!(!src.exists());
    }

    #[test]
    fn file_matches_spec_requires_size_and_optional_hash() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("f.bin");
        std::fs::write(&p, b"abc").unwrap();
        let good = ModelFileSpec {
            name: "f.bin",
            size: 3,
            sha256: Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"),
        };
        assert!(file_matches_spec(&p, &good));
        let wrong_size = ModelFileSpec {
            name: "f.bin",
            size: 2,
            sha256: None,
        };
        assert!(!file_matches_spec(&p, &wrong_size));
        let wrong_hash = ModelFileSpec {
            name: "f.bin",
            size: 3,
            sha256: Some("0".repeat(64).leak()),
        };
        assert!(!file_matches_spec(&p, &wrong_hash));
        let no_hash = ModelFileSpec {
            name: "f.bin",
            size: 3,
            sha256: None,
        };
        assert!(file_matches_spec(&p, &no_hash));
    }
}
