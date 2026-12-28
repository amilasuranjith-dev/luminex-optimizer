//! Bounded subprocess runner for the S13 and S14 modules.
//!
//! Programs are launched with an argument vector (never through a shell). Each captured stream is
//! capped, and on Windows the child is placed in a `KILL_ON_JOB_CLOSE` Job Object so timeouts and
//! module cancellation terminate the entire process tree immediately (A-14). Call from a blocking
//! context only (`spawn_blocking`).

use crate::core::error::AppResult;
use luminex_platform::job_object::KillOnCloseJob;
use std::io::Read;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};
use tokio_util::sync::CancellationToken;

const POLL_INTERVAL: Duration = Duration::from_millis(20);
const READ_CHUNK: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundedOutput {
    pub exit_code: Option<i32>,
    pub success: bool,
    pub timed_out: bool,
    pub stdout: String,
    pub stderr: String,
}

/// Runs `program` with `args`, capturing at most `cap` bytes per stream, and kills the entire
/// process tree after `timeout`.
pub fn run_bounded(
    program: &str,
    args: &[String],
    timeout: Duration,
    cap: usize,
) -> AppResult<BoundedOutput> {
    run_bounded_cancellable(program, args, timeout, cap, None)
}

/// Same as [`run_bounded`], additionally aborting immediately when `cancel` is triggered.
pub fn run_bounded_cancellable(
    program: &str,
    args: &[String],
    timeout: Duration,
    cap: usize,
    cancel: Option<CancellationToken>,
) -> AppResult<BoundedOutput> {
    if cancel.as_ref().is_some_and(CancellationToken::is_cancelled) {
        return Ok(BoundedOutput {
            exit_code: None,
            success: false,
            timed_out: true,
            stdout: String::new(),
            stderr: "Operation cancelled because module was stopped".to_string(),
        });
    }

    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: a GUI-subsystem app must not flash a console for child tools.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }

    let job = KillOnCloseJob::new().ok();
    let mut child = command.spawn()?;
    if let Some(ref j) = job {
        let _ = j.assign_pid(child.id());
    }

    let out_reader = child
        .stdout
        .take()
        .map(|s| thread::spawn(move || drain_capped(s, cap)));
    let err_reader = child
        .stderr
        .take()
        .map(|s| thread::spawn(move || drain_capped(s, cap)));

    let deadline = Instant::now() + timeout;
    let (exit_code, success, timed_out) = loop {
        match child.try_wait()? {
            Some(status) => break (status.code(), status.success(), false),
            None => {
                let cancelled = cancel.as_ref().is_some_and(CancellationToken::is_cancelled);
                if cancelled || Instant::now() >= deadline {
                    // Dropping the KillOnCloseJob kills both the child and any grandchildren
                    // holding inherited stdout/stderr pipe handles, unblocking reader threads.
                    drop(job);
                    let _ = child.kill();
                    let _ = child.wait();
                    break (None, false, true);
                }
                thread::sleep(POLL_INTERVAL);
            }
        }
    };

    Ok(BoundedOutput {
        exit_code,
        success,
        timed_out,
        stdout: join_capped(out_reader),
        stderr: join_capped(err_reader),
    })
}

/// Reads until EOF but keeps only the first `cap` bytes, so a chatty child can never block on a
/// full pipe nor grow our memory.
fn drain_capped<R: Read>(mut reader: R, cap: usize) -> Vec<u8> {
    let mut kept: Vec<u8> = Vec::new();
    let mut chunk = [0u8; READ_CHUNK];
    loop {
        match reader.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                if let Some(slice) = chunk.get(..n) {
                    let take = cap.saturating_sub(kept.len()).min(slice.len());
                    if let Some(part) = slice.get(..take) {
                        kept.extend_from_slice(part);
                    }
                }
            }
        }
    }
    kept
}

fn join_capped(handle: Option<thread::JoinHandle<Vec<u8>>>) -> String {
    match handle {
        Some(h) => h
            .join()
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
            .unwrap_or_default(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timeout_kills_a_long_running_child_tree_promptly() -> AppResult<()> {
        let args = vec!["-n".to_string(), "30".to_string(), "127.0.0.1".to_string()];
        let started = Instant::now();
        let out = run_bounded("ping", &args, Duration::from_millis(300), 1024)?;
        assert!(out.timed_out);
        assert!(!out.success);
        assert!(started.elapsed() < Duration::from_secs(4));
        Ok(())
    }

    #[test]
    fn cancellation_token_stops_child_before_timeout() -> AppResult<()> {
        let token = CancellationToken::new();
        let token_bg = token.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(120));
            token_bg.cancel();
        });
        let args = vec!["-n".to_string(), "30".to_string(), "127.0.0.1".to_string()];
        let started = Instant::now();
        let out =
            run_bounded_cancellable("ping", &args, Duration::from_secs(10), 1024, Some(token))?;
        assert!(out.timed_out);
        assert!(!out.success);
        assert!(started.elapsed() < Duration::from_secs(3));
        Ok(())
    }

    #[test]
    fn missing_program_is_an_io_error_not_a_panic() {
        let out = run_bounded(
            "luminex-definitely-missing-binary",
            &[],
            Duration::from_secs(2),
            64,
        );
        assert!(out.is_err());
    }
}
