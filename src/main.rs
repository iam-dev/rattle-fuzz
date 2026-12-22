mod diagnostics;

macro_rules! report {
    ($($arg:tt)*) => {
        crate::diagnostics::forward(format!("{}\n", format_args!($($arg)*)).as_bytes())
    };
}
// A downstream reader such as head may finish before the campaign.
fn output(line: std::fmt::Arguments<'_>) -> Result<()> {
    use std::io::{self, Write};
    match writeln!(io::stdout().lock(), "{line}") {
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        result => Ok(result?),
    }
}
macro_rules! progress {
    ($($arg:tt)*) => { crate::output(format_args!($($arg)*))? };
}
mod cases;
mod project;
mod runner;
use anyhow::{Result, ensure};
use clap::{Parser, Subcommand};
use signal_hook::{
    consts::{SIGHUP, SIGINT, SIGTERM},
    flag,
};
use std::{
    process::ExitCode,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

#[derive(Subcommand, Clone, Copy, PartialEq)]
enum Action {
    /// Create the example project in this directory
    Init,
    /// Refresh the test-only Rattle module
    Generate,
    /// Run each selected test once in smoke mode
    Test,
    /// Generate bounded scalar tuples
    Fuzz,
    /// Generate byte sequences with a fresh process for each
    Invariant,
    /// Only run saved counterexamples
    Replay,
    /// Remove saved failures and diagnostics for selected properties
    Clean {
        /// Include JSON records for properties removed from the manifest
        #[arg(long)]
        all: bool,
    },
}
#[derive(Parser)]
#[command(
    name = "rf",
    version,
    about = "Run Rattle smoke tests, properties and invariants. Without a command run all three."
)]
struct Options {
    #[arg(skip)]
    signal: Arc<AtomicUsize>,
    #[command(subcommand)]
    action: Option<Action>,
    /// Accepted cases per property
    #[arg(short = 'n', long, global = true, default_value_t = 256)]
    runs: u32,
    #[arg(short = 's', long, global = true, default_value_t = 42)]
    seed: u64,
    /// Select property names containing this text
    #[arg(long = "match", global = true)]
    filter: Option<String>,
    /// Discards per property (default: max of 256 and runs)
    #[arg(long, global = true)]
    max_rejects: Option<u32>,
    #[arg(long, global = true, default_value_t = 256)]
    shrink_limit: u32,
    #[arg(long, global = true, default_value_t = 5000)]
    timeout_ms: u64,
    #[arg(short, long, global = true)]
    verbose: bool,
}
fn execute(opt: &Options) -> Result<bool> {
    ensure!(
        opt.runs > 0 && opt.timeout_ms > 0,
        "runs and timeout must be positive"
    );
    if opt.action == Some(Action::Init) {
        project::init()?;
        progress!("Created rf.json, BUILD.bazel and src/. Build the harness before running rf.");
        return Ok(true);
    }
    let project = project::Project::load()?;
    if opt.action == Some(Action::Generate) {
        project.generate()?;
        return Ok(true);
    }
    if let Some(Action::Clean { all }) = opt.action {
        ensure!(
            !all || opt.filter.is_none(),
            "--all cannot be combined with --match"
        );
        runner::clean(&project, opt, all)?;
        return Ok(true);
    }
    for signal in [SIGHUP, SIGINT, SIGTERM] {
        flag::register_usize(signal, opt.signal.clone(), signal as usize)?;
    }
    runner::run(&project, opt)
}
fn main() -> ExitCode {
    let opt = Options::parse();
    let result = execute(&opt);
    let signal = opt.signal.load(Ordering::SeqCst);
    if signal != 0 {
        return ExitCode::from(128 + signal as u8);
    }
    let code = match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            report!("rf: {e:#}");
            ExitCode::from(2)
        }
    };
    diagnostics::finish();
    code
}
