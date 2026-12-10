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

use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

/// Upper bound on stderr lines kept for the error tail. Lines are still
/// forwarded live; only the retained tail is capped (Spec 2 AC3).
const STDERR_RING_CAP: usize = 500;

/// `errno` for "executable busy" on spawn: ETXTBSY on Unix, ERROR_SHARING_VIOLATION on Windows.
#[cfg(not(windows))]
const BUSY_SPAWN_ERRNO: i32 = 26;
#[cfg(windows)]
const BUSY_SPAWN_ERRNO: i32 = 32;

/// Kill `child`: on Unix the whole process group (the child was started as
/// a group leader, so grandchildren ffmpeg/transcribe may spawn die too),
/// elsewhere just the direct child. Caller reaps with `wait()`.
fn kill_child_tree(child: &mut Child) {
    #[cfg(unix)]
    {
        let pgid = child.id() as i32;
        if pgid > 0 {
            // SAFETY: positive pid is a group id we created via process_group(0).
            unsafe {
                libc::kill(-pgid, libc::SIGKILL);
            }
        }
    }
    let _ = child.kill();
}

use crate::domain::{CancelToken, TranscribeError};

pub struct ProcessOutput {
    pub exit_code: Option<i32>,
    pub stdout: String,
    /// Last lines of stderr, joined — enough for a user-facing error tail.
    pub stderr_tail: String,
}

impl ProcessOutput {
    /// `Ok(self)` when the child exited 0; otherwise the shared
    /// `BackendFailed { exit, stderr_tail }` mapping used by both the
    /// CLI backend and the ffmpeg preparer (Spec 4 dedupe).
    pub(crate) fn ensure_success(self) -> Result<Self, TranscribeError> {
        match self.exit_code {
            Some(0) => Ok(self),
            code => Err(TranscribeError::BackendFailed {
                exit: code,
                stderr_tail: self.stderr_tail,
            }),
        }
    }
}

/// One line of child output, forwarded as it arrives (Spec 9).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OutputLine {
    Stdout(String),
    Stderr(String),
}

/// Run `exe args…`, forwarding output lines to `on_line` as they arrive.
/// Both streams are still collected in full: stderr feeds the error tail,
/// stdout is returned verbatim (modulo line joining) in `ProcessOutput`.
/// Returns `Err(Cancelled)` (child killed + reaped) if `cancel` fires.
pub fn run_process(
    exe: &Path,
    args: &[std::ffi::OsString],
    cancel: &CancelToken,
    on_line: &mut dyn FnMut(OutputLine),
) -> Result<ProcessOutput, TranscribeError> {
    let mut cmd = Command::new(exe);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // Own process group on Unix so cancel can kill the whole tree.
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    // No console window flash for CLI children on Windows (GUI subsystem app).
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    // A just-written executable can briefly fail with ETXTBSY (26 on Unix,
    // sharing violation 32 on Windows) — freshly extracted download, or a
    // stub script in tests. Retry briefly (bounded).
    let mut child: Child = {
        let mut attempt = 0u32;
        loop {
            match cmd.spawn() {
                Ok(c) => break c,
                Err(e) if e.raw_os_error() == Some(BUSY_SPAWN_ERRNO) && attempt < 40 => {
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

    // stdout drain thread -> lines via channel (Spec 9: forwarded live
    // so a streaming backend's transcript can be shown as it arrives;
    // the lines are also reassembled into the returned stdout).
    let (out_tx, out_rx) = mpsc::channel::<String>();
    if let Some(stdout) = child.stdout.take() {
        std::thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines() {
                match line {
                    Ok(l) => {
                        if out_tx.send(l).is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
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

    let mut stderr_ring: VecDeque<String> = VecDeque::new();
    let mut stdout_lines: Vec<String> = Vec::new();
    // Forward a stderr line: keep the tail ring, then emit live.
    macro_rules! push_stderr {
        ($line:expr) => {{
            let line: String = $line;
            if stderr_ring.len() >= STDERR_RING_CAP {
                stderr_ring.pop_front();
            }
            stderr_ring.push_back(line.clone());
            on_line(OutputLine::Stderr(line));
        }};
    }
    macro_rules! push_stdout {
        ($line:expr) => {{
            let line: String = $line;
            stdout_lines.push(line.clone());
            on_line(OutputLine::Stdout(line));
        }};
    }
    let status;
    loop {
        // Forward any lines that arrived.
        while let Ok(line) = err_rx.try_recv() {
            push_stderr!(line);
        }
        while let Ok(line) = out_rx.try_recv() {
            push_stdout!(line);
        }
        match child.try_wait() {
            Ok(Some(s)) => {
                status = s;
                break;
            }
            Ok(None) => {
                if cancel.is_cancelled() {
                    kill_child_tree(&mut child);
                    let _ = child.wait();
                    return Err(TranscribeError::Cancelled);
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(e) => {
                kill_child_tree(&mut child);
                let _ = child.wait();
                return Err(TranscribeError::Io(format!(
                    "waiting on {}: {e}",
                    exe.display()
                )));
            }
        }
    }

    // Child exited: collect remaining output. Channels close when the
    // drain threads hit EOF, which follows process exit. Brief grace
    // period for both threads to flush trailing lines (Spec 9 keeps the
    // stdout grace too, so the last transcript lines are not dropped).
    let deadline = std::time::Instant::now() + Duration::from_millis(200);
    let mut out_done = false;
    let mut err_done = false;
    loop {
        let mut progressed = false;
        if !err_done {
            match err_rx.try_recv() {
                Ok(line) => {
                    push_stderr!(line);
                    progressed = true;
                }
                Err(mpsc::TryRecvError::Disconnected) => err_done = true,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if !out_done {
            match out_rx.try_recv() {
                Ok(line) => {
                    push_stdout!(line);
                    progressed = true;
                }
                Err(mpsc::TryRecvError::Disconnected) => out_done = true,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if out_done && err_done {
            break;
        }
        if !progressed {
            if std::time::Instant::now() >= deadline {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    let stderr_lines: Vec<String> = stderr_ring.into_iter().collect();
    // Reassembled stdout: `lines()` stripped the separators, so re-join
    // with '\n' (parsers trim/split on lines, so this is lossless for
    // every consumer here).
    let mut stdout = stdout_lines.join("\n");
    if !stdout.is_empty() {
        stdout.push('\n');
    }
    Ok(ProcessOutput {
        exit_code: status.code(),
        stdout,
        stderr_tail: tail_lines(&stderr_lines, 10),
    })
}

/// Run `exe args…` expecting a fast exit 0 within `timeout` (readiness
/// probes: `--help`, `--version`). False on spawn failure, timeout kill,
/// or non-zero exit.
pub fn probe_ok(exe: &Path, args: &[std::ffi::OsString], timeout: Duration) -> bool {
    let cancel = CancelToken::new();
    let timer_cancel = cancel.clone();
    std::thread::spawn(move || {
        std::thread::sleep(timeout);
        timer_cancel.cancel();
    });
    matches!(
        run_process(exe, args, &cancel, &mut |_| {}),
        Ok(out) if out.exit_code == Some(0)
    )
}

pub fn tail_lines(lines: &[String], n: usize) -> String {
    let start = lines.len().saturating_sub(n);
    lines[start..].join("\n")
}
