use super::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::PathBuf;

pub(super) fn digest(bin: &Path) -> Result<String> {
    let mut hash = Sha256::new();
    std::io::copy(&mut fs::File::open(bin)?, &mut hash)?;
    Ok(format!("{:x}", hash.finalize()))
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum State {
    Pending,
    Confirmed,
    Unstable,
}
#[derive(Serialize, Deserialize)]
struct Record {
    #[serde(default)]
    state: Option<State>,
    protocol: String,
    property: String,
    schema_sha256: String,
    binary_sha256: String,
    seed: u64,
    original: Vec<u64>,
    input: Vec<u64>,
    outcome: Outcome,
    attempts: u32,
}
fn path(kind: &str, p: &Property) -> PathBuf {
    Path::new(".rf").join(kind).join(format!("{}.json", p.name))
}
pub(crate) fn clean(project: &Project, opt: &Options, all: bool) -> Result<()> {
    let root = Path::new(".rf");
    ensure!(!root.is_symlink(), "refusing to clean a symlinked .rf");
    let mut targets = Vec::new();
    for kind in ["failures", "diagnostics"] {
        let dir = root.join(kind);
        ensure!(
            !dir.is_symlink(),
            "refusing to clean symlinked {}",
            dir.display()
        );
        if !dir.try_exists()? {
            continue;
        }
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let file = entry.path();
            if !entry.file_type()?.is_file() || file.extension().is_none_or(|e| e != "json") {
                continue;
            }
            if !all
                && !project.properties.iter().any(|p| {
                    path(kind, p) == file && opt.filter.as_ref().is_none_or(|s| p.name.contains(s))
                })
            {
                continue;
            }
            targets.push(file);
        }
    }
    // Complete validation and enumeration before deleting the first record.
    for file in targets {
        fs::remove_file(&file)?;
        progress!("Removed {}", file.display());
    }
    Ok(())
}
fn write_private(path: PathBuf, data: &impl Serialize) -> Result<()> {
    let dir = path.parent().unwrap();
    fs::create_dir_all(dir)?;
    let temp = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer_pretty(temp.as_file(), data)?;
    temp.as_file().sync_all()?;
    temp.persist(path)?;
    Ok(())
}
impl Test<'_> {
    pub(super) fn path(&self) -> PathBuf {
        path("failures", self.property)
    }
    fn schema(&self, canonical: bool) -> Result<String> {
        let mut args = self.property.args.clone();
        if canonical {
            for arg in &mut args {
                if arg.max == Some(arg.limit()) {
                    arg.max = None;
                }
            }
        }
        Ok(format!("{:x}", Sha256::digest(serde_json::to_vec(&args)?)))
    }
    fn save(&self, r: &Record) -> Result<()> {
        write_private(self.path(), r)
    }
    pub(super) fn diagnostic(&self, input: &[u64], seed: u64, error: &anyhow::Error) -> Result<()> {
        write_private(
            path("diagnostics", self.property),
            &serde_json::json!({
                "property":self.name,"seed":seed,"input":input,"binary_sha256":self.digest,
                "error":format!("{error:#}")
            }),
        )
    }
    pub(super) fn replay(&self) -> Result<bool> {
        let path = self.path();

        let record: Record = serde_json::from_slice(&fs::read(path)?)?;
        ensure!(
            record.protocol == "rf1"
                && record.property == self.name
                && (record.schema_sha256 == self.schema(true)?
                    || record.schema_sha256 == self.schema(false)?),
            "incompatible property or schema for {}",
            self.name
        );
        ensure!(
            self.property.valid(&record.input)
                && self.property.valid(&record.original)
                && !matches!(record.outcome, Outcome::Pass | Outcome::Reject),
            "invalid failure record"
        );
        if record.binary_sha256 != self.digest {
            report!(
                "warning: binary changed from {} to {}",
                record.binary_sha256,
                self.digest
            )
        }
        if self.opt.action == Some(Action::Replay) {
            self.check_binary()?;
        }
        let result = self.launch_with_seed(Some(&record.input), record.seed)?;
        let state = match record.state {
            Some(State::Confirmed) => "confirmed",
            Some(State::Pending) => "pending",
            Some(State::Unstable) => "unstable",
            None => "legacy",
        };
        progress!(
            "{} replay {:?}: {result:?} (saved state: {state})",
            self.name,
            record.input
        );
        match result {
            Outcome::Pass => Ok(true),
            Outcome::Reject => bail!("saved case now rejected"),
            // v0.1.1 recorded only the signal, even for native panics.
            Outcome::Panic { signal, .. } if record.outcome == Outcome::Signal(signal) => Ok(false),
            other if other == record.outcome => Ok(false),
            Outcome::Panic {
                signal,
                fingerprint,
            } => {
                if let Outcome::Panic {
                    signal: old_signal,
                    fingerprint: old,
                } = &record.outcome
                {
                    if *old_signal == signal {
                        if let (Some(previous), Some(current)) = (
                            old.strip_prefix("location:"),
                            fingerprint.strip_prefix("location:"),
                        ) {
                            bail!(
                                "different failure: panic location changed from {previous} to {current}. Check whether the source moved or a different panic occurred"
                            );
                        }
                    }
                }
                bail!(
                    "different failure: expected {:?}, got panic with signal {signal} and fingerprint {fingerprint}",
                    record.outcome
                )
            }
            other => bail!(
                "different failure: expected {:?}, got {other:?}",
                record.outcome
            ),
        }
    }
    pub(super) fn failure(&self, x: Vec<u64>, outcome: Outcome) -> Result<bool> {
        let mut r = Record {
            state: Some(State::Pending),
            protocol: "rf1".into(),
            property: self.name.clone(),
            schema_sha256: self.schema(true)?,
            binary_sha256: self.digest.into(),
            seed: self.opt.seed,
            original: x.clone(),
            input: x.clone(),
            outcome: outcome.clone(),
            attempts: 0,
        };
        self.save(&r)?;
        report!(
            "{}: {outcome:?} {x:?}, saved to {}",
            self.name,
            self.path().display()
        );
        if self.launch(Some(&x))? != outcome {
            r.state = Some(State::Unstable);
            self.save(&r)?;
            bail!("unstable failure, original retained")
        }
        r.state = Some(State::Confirmed);
        self.save(&r)?;
        if !matches!(outcome, Outcome::Fail | Outcome::Panic { .. }) {
            return Ok(false);
        }
        let mut unstable = 0;
        let reduction = cases::reduce(self.property, x, self.opt.shrink_limit, |candidate| {
            r.attempts += 1;
            if self.launch(Some(candidate))? != outcome {
                return Ok(false);
            }
            if self.launch(Some(candidate))? != outcome {
                unstable += 1;
                return Ok(false);
            }
            r.input = candidate.to_vec();
            self.save(&r)?;
            Ok(true)
        });
        self.save(&r)?;
        if unstable > 0 {
            report!(
                "{} skipped {unstable} unstable shrink candidate(s)",
                self.name
            );
        }
        let summary = match reduction {
            Err(error) => format!("reduction stopped: {error:#}; retained"),
            Ok(cases::Reduction::Limit) => "shrink limit reached; retained".into(),
            Ok(cases::Reduction::Complete) if r.original == r.input => {
                "no smaller confirmed case; retained".into()
            }
            Ok(cases::Reduction::Complete) => "reduced to".into(),
        };
        report!(
            "{} {summary} {:?} in {} attempts",
            self.name,
            r.input,
            r.attempts
        );
        Ok(false)
    }
}
