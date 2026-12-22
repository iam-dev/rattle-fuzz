mod capture;
mod panic;
mod replay;
use crate::{
    Action, Options, cases,
    project::{Project, Property},
};
use anyhow::{Context, Result, bail, ensure};
pub(crate) use replay::clean;
use std::{
    collections::{HashMap, HashSet},
    fs,
    os::unix::process::ExitStatusExt,
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

#[derive(serde::Serialize, serde::Deserialize, Debug, PartialEq, Eq, Clone)]
enum Outcome {
    Pass,
    Reject,
    Fail,
    Timeout,
    Signal(i32),
    Panic { signal: i32, fingerprint: String },
}
struct Test<'a> {
    name: String,
    digest: &'a str,
    opt: &'a Options,
    bin: &'a Path,
    id: &'a str,
    property: &'a Property,
}
fn invoke(
    opt: &Options,
    bin: &Path,
    id: &str,
    name: &str,
    input: Option<&[u64]>,
) -> Result<Outcome> {
    let mut command = Command::new(bin);
    command.arg(id).stdin(Stdio::null());
    if let Some(xs) = input {
        command.arg("rf1").args(xs.iter().map(u64::to_string));
    }
    if opt.verbose {
        report!("{command:?}")
    }
    let (status, data, stderr) = capture::run(
        &mut command,
        Duration::from_millis(opt.timeout_ms),
        &opt.signal,
    )?;
    if input.is_none()
        && !data.is_empty()
        && (opt.verbose || status.and_then(|s| s.code()) != Some(50))
    {
        report!("{}", String::from_utf8_lossy(&data));
    }
    if input.is_some() && opt.verbose {
        let mut lines = data.split_inclusive(|&b| b == b'\n').peekable();
        while let Some(line) = lines.next() {
            // Generated wrappers prepend one separator newline to the reply.
            if line == b"\n" && lines.peek().is_some_and(|next| next.starts_with(b"RF1 ")) {
                continue;
            }
            if !line.starts_with(b"RF1 ") {
                crate::diagnostics::forward(line);
            }
        }
    }
    let Some(status) = status else {
        return Ok(Outcome::Timeout);
    };
    if let Some(signal) = status.signal() {
        return Ok(match panic::fingerprint(&stderr) {
            Some(fingerprint) => Outcome::Panic {
                signal,
                fingerprint,
            },
            None => Outcome::Signal(signal),
        });
    }
    let code = status.code().unwrap();
    if code == 52 {
        bail!("unknown test ID {}. Rebuild the test list", id)
    }
    if input.is_none() {
        return match code {
            50 => Ok(Outcome::Pass),
            51 => Ok(Outcome::Fail),
            _ => bail!("unexpected smoke exit {code}"),
        };
    }
    let mut replies = data
        .split_inclusive(|&b| b == b'\n')
        .filter(|l| l.starts_with(b"RF1 "));
    let line = replies
        .next()
        .context("protocol: missing RF1 acknowledgment")?;
    ensure!(
        replies.next().is_none(),
        "protocol: duplicate acknowledgment"
    );
    for (word, exit, outcome) in [
        ("pass", 50, Outcome::Pass),
        ("reject", 50, Outcome::Reject),
        ("fail", 51, Outcome::Fail),
    ] {
        if code == exit && line == format!("RF1 {} {word}\n", name).as_bytes() {
            return Ok(outcome);
        }
    }
    bail!(
        "protocol: unexpected acknowledgment {:?} with exit {code}",
        String::from_utf8_lossy(line)
    )
}
impl Test<'_> {
    fn check_binary(&self) -> Result<()> {
        let mut command = Command::new(self.bin);
        command.args([self.id, "rf-check"]).stdin(Stdio::null());
        let (status, data, _) = capture::run(
            &mut command,
            Duration::from_millis(self.opt.timeout_ms),
            &self.opt.signal,
        )?;
        let status = status
            .with_context(|| format!("{}: wrapper fingerprint check timed out", self.name))?;
        let expected = format!(
            "RF1 {} {}\n",
            self.property.name,
            self.property.fingerprint()
        );
        ensure!(
            status.code() == Some(50) && data == expected.as_bytes(),
            "{}: wrapper fingerprint check failed; rebuild the harness and refresh the test list",
            self.name
        );
        Ok(())
    }

    fn launch(&self, input: Option<&[u64]>) -> Result<Outcome> {
        self.launch_with_seed(input, self.opt.seed)
    }
    fn launch_with_seed(&self, input: Option<&[u64]>, seed: u64) -> Result<Outcome> {
        invoke(self.opt, self.bin, self.id, &self.property.name, input).map_err(|error| {
            if self.opt.signal.load(std::sync::atomic::Ordering::SeqCst) != 0 {
                return error;
            }
            if let Some(xs) = input {
                if let Err(save_error) = self.diagnostic(xs, seed, &error) {
                    report!("unable to save diagnostic: {save_error:#}");
                }
                error.context(format!("{} seed {} input {xs:?}", self.name, seed))
            } else {
                error.context(self.name.clone())
            }
        })
    }
    fn campaign(&self) -> Result<bool> {
        let p = self.property;
        let start = Instant::now();
        let (mut accepted, mut rejected) = (0u32, 0u64);
        for input in cases::stream(p, self.opt.seed) {
            match self.launch(Some(&input))? {
                Outcome::Pass => accepted += 1,
                Outcome::Reject => {
                    rejected += 1;
                    ensure!(
                        rejected
                            <= u64::from(self.opt.max_rejects.unwrap_or(self.opt.runs.max(256))),
                        "{}: reject budget exhausted after {rejected} discards; adjust --max-rejects or input bounds",
                        p.name
                    )
                }
                other => return self.failure(input, other),
            }
            if accepted == self.opt.runs {
                break;
            }
        }
        progress!(
            "{}: {accepted} accepted, {rejected} rejected, {:.1} cases/s, seed {}",
            p.name,
            accepted as f64 / start.elapsed().as_secs_f64(),
            self.opt.seed
        );
        Ok(true)
    }
}
pub fn run(project: &Project, opt: &Options) -> Result<bool> {
    if let Some(argv) = &project.build {
        capture::build(argv, &opt.signal)?;
    } else {
        report!("warning: no build command configured; cannot confirm harness freshness");
    }
    let list = fs::read_to_string(&project.list).context("read test list")?;
    let mut units = Vec::new();
    let mut ids = HashSet::new();
    let mut tests = HashMap::new();
    for line in list.lines() {
        let fields: Vec<_> = line.split_whitespace().collect();
        ensure!(fields.len() >= 2, "invalid test list");
        match &fields[2..] {
            [] | ["ignored"] | ["panics"] => (),
            ["panics", bytes]
                if bytes.len() % 2 == 0 && bytes.bytes().all(|c| c.is_ascii_hexdigit()) => {}
            _ => bail!("invalid test annotation: {line}"),
        }
        let id = fields[0];
        let name = fields[1];
        if fields.len() == 2
            && !name.starts_with(&format!("{}::rf_generated::", project.crate_name))
            && opt.filter.as_ref().is_none_or(|s| name.contains(s))
        {
            units.push((id, name));
        }
        ensure!(
            id.len() == 16
                && id
                    .bytes()
                    .all(|c| c.is_ascii_digit() || matches!(c, b'a'..=b'f'))
                && ids.insert(id),
            "invalid or duplicate ID {id}"
        );
        ensure!(
            tests.insert(fields[1], (id, fields.len())).is_none(),
            "duplicate test name"
        );
    }
    let bin = project.harness.canonicalize().context("locate harness")?;
    let digest = replay::digest(&bin)?;
    let mut selected = vec![];
    for p in &project.properties {
        if opt.filter.as_ref().is_some_and(|s| !p.name.contains(s))
            || matches!(
                (opt.action, p.vector()),
                (Some(Action::Fuzz), true) | (Some(Action::Invariant), false)
            )
        {
            continue;
        }
        let name = format!("{}::rf_generated::{}", project.crate_name, p.name);
        let &(id, count) = tests
            .get(name.as_str())
            .with_context(|| format!("missing {name}"))?;
        ensure!(count == 2, "ignored or expected-panic test {name}");
        selected.push(Test {
            name,
            digest: &digest,
            opt,
            bin: &bin,
            id,
            property: p,
        });
    }
    let smoke = opt.action.is_none() || opt.action == Some(Action::Test);
    ensure!(
        !selected.is_empty() || (smoke && !units.is_empty()),
        "no matching tests"
    );
    if !selected.is_empty() {
        project.check_source()?;
        if opt.action != Some(Action::Replay) {
            for test in &selected {
                test.check_binary()?;
            }
        }
    }
    if smoke {
        for (id, name) in units {
            let result = invoke(opt, &bin, id, name, None)?;
            progress!("{name}: {result:?}");
            if result != Outcome::Pass {
                return Ok(false);
            }
        }
        for test in &selected {
            let result = test.launch(None)?;
            progress!("{} smoke: {result:?}", test.property.name);
            if result != Outcome::Pass {
                return Ok(false);
            }
        }
    }
    if opt.action != Some(Action::Test) {
        let mut replayed = 0;
        for test in &selected {
            if !test.path().try_exists()? {
                continue;
            }
            replayed += 1;
            if !test.replay()? {
                return Ok(false);
            }
        }
        if opt.action == Some(Action::Replay) && replayed == 0 {
            progress!("no saved cases for selected properties");
        }
        if opt.action != Some(Action::Replay) {
            for test in selected {
                if !test.campaign()? {
                    return Ok(false);
                }
            }
        }
    }
    Ok(true)
}
