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
pub(crate) fn clean(project: &Project, opt: &Options) -> Result<()> {
    for p in &project.properties {
        if opt.filter.as_ref().is_some_and(|s| !p.name.contains(s)) {
            continue;
        }
        for kind in ["failures", "diagnostics"] {
            let file = path(kind, p);
            if file.try_exists()? {
                fs::remove_file(&file)?;
                println!("Removed {}", file.display());
            }
        }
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
    fn path(&self) -> PathBuf {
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
        if !path.try_exists()? {
            return Ok(true);
        }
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
            eprintln!(
                "warning: binary changed from {} to {}",
                record.binary_sha256, self.digest
            )
        }
        let result = self.launch_with_seed(Some(&record.input), record.seed)?;
        println!("{} replay {:?}: {result:?}", self.name, record.input);
        match result {
            Outcome::Pass => Ok(true),
            Outcome::Reject => bail!("saved case now rejected"),
            other if other == record.outcome => Ok(false),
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
            outcome,
            attempts: 0,
        };
        self.save(&r)?;
        eprintln!(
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
        if outcome != Outcome::Fail {
            return Ok(false);
        }
        let mut best = x;
        while r.attempts < self.opt.shrink_limit {
            let mut next = None;
            for candidate in cases::smaller(self.property, &best) {
                if r.attempts == self.opt.shrink_limit {
                    break;
                }
                r.attempts += 1;
                if self.launch(Some(&candidate))? == Outcome::Fail {
                    next = Some(candidate);
                    break;
                }
            }
            match next {
                Some(v) => best = v,
                None => break,
            }
        }
        if self.launch(Some(&best))? != outcome {
            r.state = Some(State::Unstable);
            self.save(&r)?;
            bail!("unstable reduction, original retained")
        }
        r.input = best;
        self.save(&r)?;
        eprintln!(
            "{} reduced to {:?} in {} attempts",
            self.name, r.input, r.attempts
        );
        Ok(false)
    }
}
