use anyhow::{Context, Result, ensure};
use rustix::process::{WaitId, WaitIdOptions, waitid};
use rustix::{
    event::{PollFd, PollFlags, poll},
    process::{Pid, Signal, kill_process_group},
};
use std::{
    io::Write,
    os::{fd::OwnedFd, unix::process::CommandExt},
    process::{Child, Command, ExitStatus, Stdio},
    time::{Duration, Instant},
};

const LIMIT: usize = 1024 * 1024;

// Drain both pipes while the harness runs. Keep the leader unreaped until
// the pipes close so its process group remains addressable on timeout.
fn collect(
    child: &mut Child,
    timeout: Duration,
    out: &mut Vec<u8>,
    err: &mut Vec<u8>,
) -> Result<bool> {
    let start = Instant::now();
    let stdout: OwnedFd = child.stdout.take().unwrap().into();
    let stderr: OwnedFd = child.stderr.take().unwrap().into();
    let mut streams = vec![(stdout, out), (stderr, err)];
    let mut remaining = LIMIT;
    let mut buf = [0u8; 8192];
    while !streams.is_empty() {
        let Some(left) = timeout.checked_sub(start.elapsed()) else {
            return Ok(false);
        };
        let mut fds: Vec<_> = streams
            .iter()
            .map(|(fd, _)| PollFd::new(fd, PollFlags::IN))
            .collect();
        match poll(&mut fds, Some(&left.try_into()?)) {
            Ok(0) => return Ok(false),
            Err(rustix::io::Errno::INTR) => continue,
            result => {
                result?;
            }
        }
        let ready: Vec<_> = fds.iter().map(|fd| !fd.revents().is_empty()).collect();
        for i in (0..streams.len()).rev() {
            if !ready[i] {
                continue;
            }
            let (fd, data) = &mut streams[i];
            let n = match rustix::io::read(&*fd, &mut buf) {
                Err(rustix::io::Errno::INTR) => continue,
                result => result?,
            };
            if n == 0 {
                streams.remove(i);
                continue;
            }
            ensure!(n <= remaining, "harness output exceeds 1 MiB");
            remaining -= n;
            data.extend_from_slice(&buf[..n]);
        }
    }
    // Observe exit without reaping, so a group ID cannot be reused before cleanup.
    let flags = WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT;
    loop {
        match waitid(WaitId::Pid(Pid::from_child(child)), flags) {
            Ok(Some(_)) => return Ok(true),
            Err(rustix::io::Errno::INTR) => continue,
            Err(e) => return Err(e.into()),
            Ok(None) => {}
        }
        let Some(left) = timeout.checked_sub(start.elapsed()) else {
            return Ok(false);
        };
        std::thread::sleep(left.min(Duration::from_micros(100)));
    }
}

pub(super) fn run(
    command: &mut Command,
    timeout: Duration,
) -> Result<(Option<ExitStatus>, Vec<u8>)> {
    let mut child = command
        .process_group(0)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("launch harness")?;
    let mut out = Vec::new();
    let mut err = Vec::new();
    let finished = collect(&mut child, timeout, &mut out, &mut err);
    // Descendants may still be alive even after the leader closed both pipes.
    let cleanup = kill_process_group(Pid::from_child(&child), Signal::KILL);
    if cleanup.is_err() {
        let _ = child.kill();
    }
    let status = child.wait()?;
    std::io::stderr().write_all(&err)?;
    if let Err(e) = cleanup {
        if e != rustix::io::Errno::SRCH {
            return Err(e.into());
        }
    }
    Ok((finished?.then_some(status), out))
}
