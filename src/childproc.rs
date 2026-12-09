//! Subprocess execution shared by the ffmpeg preparer and the CLI backend.
//!
//! Invariants (Spec 1, consultation risks):
//! - fixed argv, never a shell;
//! - stdout and stderr are drained on separate threads (a full pipe can
//!   never deadlock the child while we wait);
//! - stderr lines are forwarded as log lines while the child runs;
//! - cancellation kills *and reaps* the child promptly;
//! - env is inherited unchanged (the probed upstream binary finds its
//!   bundled libtorch via `$ORIGIN/libtorch/lib`, no `LD_LIBRARY_PATH`
//!   needed — proven in the Phase 1 probe).

use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use crate::domain::{CancelToken, TranscribeError};

pub struct ProcessOutput {
    pub exit_code: Option<i32>,
    pub stdout: String,
    /// Last lines of stderr, joined — enough for a user-facing error tail.
    pub stderr_tail: String,
}

/// Run `exe args…`, forwarding stderr lines to `on_log` as they arrive.
/// Returns `Err(Cancelled)` (child killed + reaped) if `cancel` fires.
pub fn run_process(
    exe: &Path,
    args: &[std::ffi::OsString],
    cancel: &CancelToken,
    on_log: &mut dyn FnMut(String),
) -> Result<ProcessOutput, TranscribeError> {
    let mut cmd = Command::new(exe);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    // A just-written executable can briefly fail with ETXTBSY (26) —
    // freshly extracted download, or a stub script in tests. Retry briefly (bounded).
    let mut child: Child = {
        let mut attempt = 0u32;
        loop {
            match cmd.spawn() {
                Ok(c) => break c,
                Err(e) if e.raw_os_error() == Some(26) && attempt < 40 => {
                    attempt += 1;
                    std::thread::sleep(Duration::from_millis(25));
                }
                Err(e) => {
                    return Err(if e.kind() == std::io::ErrorKind::NotFound {
                        TranscribeError::BackendNotFound {
                            path: exe.to_path_buf(),
                        }
                    } else {
                        TranscribeError::Io(format!("failed to spawn {}: {e}", exe.display()))
                    });
                }
            }
        }
    };

    // stdout drain thread -> bytes via channel.
    let (out_tx, out_rx) = mpsc::channel::<Vec<u8>>();
    if let Some(mut stdout) = child.stdout.take() {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = stdout.read_to_end(&mut buf);
            let _ = out_tx.send(buf);
        });
    }

    // stderr drain thread -> lines via channel; also kept for the tail.
    let (err_tx, err_rx) = mpsc::channel::<String>();
    if let Some(stderr) = child.stderr.take() {
        std::thread::spawn(move || {
            let reader = BufReader::new(stderr);
            for line in reader.lines() {
                match line {
                    Ok(l) => {
                        if err_tx.send(l).is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        });
    }

    let mut stderr_lines: Vec<String> = Vec::new();
    let status;
    loop {
        // Forward any log lines that arrived.
        while let Ok(line) = err_rx.try_recv() {
            stderr_lines.push(line.clone());
            on_log(line);
        }
        match child.try_wait() {
            Ok(Some(s)) => {
                status = s;
                break;
            }
            Ok(None) => {
                if cancel.is_cancelled() {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(TranscribeError::Cancelled);
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(TranscribeError::Io(format!("waiting on {}: {e}", exe.display())));
            }
        }
    }

    // Child exited: collect remaining output. Channels close when the
    // drain threads hit EOF, which follows process exit.
    let stdout_bytes = out_rx.recv_timeout(Duration::from_secs(5)).unwrap_or_default();
    while let Ok(line) = err_rx.try_recv() {
        stderr_lines.push(line.clone());
        on_log(line);
    }
    // Brief grace period for the stderr thread to flush trailing lines.
    let deadline = std::time::Instant::now() + Duration::from_millis(200);
    loop {
        match err_rx.recv_timeout(Duration::from_millis(25)) {
            Ok(line) => {
                stderr_lines.push(line.clone());
                on_log(line);
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if std::time::Instant::now() >= deadline {
                    break;
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }

    Ok(ProcessOutput {
        exit_code: status.code(),
        stdout: String::from_utf8_lossy(&stdout_bytes).to_string(),
        stderr_tail: tail_lines(&stderr_lines, 10),
    })
}

pub fn tail_lines(lines: &[String], n: usize) -> String {
    let start = lines.len().saturating_sub(n);
    lines[start..].join("\n")
}
