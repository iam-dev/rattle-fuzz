use anyhow::{Context, Result, ensure};
use rustix::{
    event::{PollFd, PollFlags, poll},
    process::{Pid, Signal, WaitId, WaitIdOptions, kill_process_group, waitid},
};
use std::{
    os::{fd::OwnedFd, unix::process::CommandExt},
    process::{Child, Command, ExitStatus, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
    time::{Duration, Instant},
};

const LIMIT: usize = 1024 * 1024;

fn interrupted(signal: &AtomicUsize) -> Result<()> {
    ensure!(signal.load(Ordering::SeqCst) == 0, "interrupted");
    Ok(())
}

// Observe exit without reaping. The group ID cannot be reused until cleanup.
fn exited(pid: Pid) -> Result<bool> {
    let flags = WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT;
    loop {
        match waitid(WaitId::Pid(pid), flags) {
            Err(rustix::io::Errno::INTR) => continue,
            result => return Ok(result?.is_some()),
        }
    }
}

fn collect(
    child: &mut Child,
    timeout: Duration,
    out: &mut Vec<u8>,
    err: &mut Vec<u8>,
    signal: &AtomicUsize,
) -> Result<bool> {
    let start = Instant::now();
    let pid = Pid::from_child(child);
    let stdout: OwnedFd = child.stdout.take().unwrap().into();
    let stderr: OwnedFd = child.stderr.take().unwrap().into();
    let mut streams = vec![(stdout, false), (stderr, true)];
    let mut remaining = LIMIT;
    let mut buf = [0u8; 8192];
    let mut finished = false;
    loop {
        interrupted(signal)?;
        // A descendant can keep either pipe open after a successful exit.
        // Stop the group, then drain only bytes already waiting in the pipes.
        if !finished && exited(pid)? {
            finished = true;
            stop_group(pid)?;
        }
        let wait = if finished {
            if streams.is_empty() {
                return Ok(true);
            }
            Duration::ZERO
        } else {
            let Some(left) = timeout.checked_sub(start.elapsed()) else {
                return Ok(false);
            };
            // Bound signal and exit detection latency even without pipe activity.
            let interval = if streams.is_empty() {
                Duration::from_micros(100)
            } else {
                Duration::from_millis(10)
            };
            left.min(interval)
        };
        let mut fds: Vec<_> = streams
            .iter()
            .map(|(fd, _)| PollFd::new(fd, PollFlags::IN))
            .collect();
        match poll(&mut fds, Some(&wait.try_into()?)) {
            Ok(0) if finished => return Ok(true),
            Ok(0) | Err(rustix::io::Errno::INTR) => continue,
            result => {
                result?;
            }
        }
        let ready: Vec<_> = fds.iter().map(|fd| !fd.revents().is_empty()).collect();
        for i in (0..streams.len()).rev() {
            if !ready[i] {
                continue;
            }
            let (fd, is_stderr) = &streams[i];
            let n = match rustix::io::read(fd, &mut buf) {
                Err(rustix::io::Errno::INTR) => continue,
                result => result?,
            };
            if n == 0 {
                streams.remove(i);
                continue;
            }
            ensure!(n <= remaining, "harness output exceeds 1 MiB");
            remaining -= n;
            if *is_stderr {
                err.extend_from_slice(&buf[..n]);
                crate::diagnostics::forward(&buf[..n])
            } else {
                out.extend_from_slice(&buf[..n]);
            }
        }
    }
}

fn stop_group(pid: Pid) -> Result<()> {
    match kill_process_group(pid, Signal::KILL) {
        Ok(()) | Err(rustix::io::Errno::SRCH) => Ok(()),
        Err(e) => Err(e.into()),
    }
}

// Builds send both output streams to stderr and have no per-case deadline.
// Observe the group leader before reaping so cancellation cannot hit a reused PID.
pub(super) fn build(argv: &[String], signal: &AtomicUsize) -> Result<()> {
    interrupted(signal)?;
    let mut child = Command::new(&argv[0])
        .args(&argv[1..])
        .stdout(std::io::stderr())
        .stdin(Stdio::null())
        .process_group(0)
        .spawn()
        .context("launch build")?;
    let pid = Pid::from_child(&child);
    let result = loop {
        if let Err(e) = interrupted(signal) {
            break Err(e);
        }
        match exited(pid) {
            Ok(true) => break Ok(()),
            Ok(false) => std::thread::sleep(Duration::from_millis(20)),
            Err(e) => break Err(e),
        }
    };
    if result.is_err() && stop_group(pid).is_err() {
        let _ = child.kill();
    }
    let status = child.wait()?;
    result?;
    interrupted(signal)?;
    ensure!(status.success(), "build failed: {status}");
    Ok(())
}

pub(super) fn run(
    command: &mut Command,
    timeout: Duration,
    signal: &AtomicUsize,
) -> Result<(Option<ExitStatus>, Vec<u8>, Vec<u8>)> {
    interrupted(signal)?;
    let mut child = command
        .process_group(0)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("launch harness")?;
    let mut out = Vec::new();
    let mut err = Vec::new();
    let finished = collect(&mut child, timeout, &mut out, &mut err, signal);
    // Always reap the leader, including on cancellation and read errors.
    let cleanup = if matches!(finished, Ok(true)) {
        Ok(())
    } else {
        stop_group(Pid::from_child(&child))
    };
    if cleanup.is_err() {
        let _ = child.kill();
    }
    let status = child.wait()?;
    cleanup?;
    interrupted(signal)?;
    Ok((finished?.then_some(status), out, err))
}
