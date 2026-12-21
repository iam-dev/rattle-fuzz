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
struct Record {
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
impl Test<'_> {
    fn path(&self) -> PathBuf {
        Path::new(".rf/failures").join(format!("{}.json", self.property.name))
    }
    fn schema(&self) -> Result<String> {
        Ok(format!(
            "{:x}",
            Sha256::digest(serde_json::to_vec(&self.property.args)?)
        ))
    }
    fn save(&self, r: &Record) -> Result<()> {
        let path = self.path();
        let dir = path.parent().unwrap();
        fs::create_dir_all(dir)?;
        let temp = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer_pretty(temp.as_file(), r)?;
        temp.as_file().sync_all()?;
        temp.persist(path)?;
        Ok(())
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
                && record.schema_sha256 == self.schema()?,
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
        let result = self.launch(Some(&record.input))?;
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
            protocol: "rf1".into(),
            property: self.name.clone(),
            schema_sha256: self.schema()?,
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
        ensure!(
            self.launch(Some(&x))? == outcome,
            "unstable failure, original retained"
        );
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
        ensure!(
            self.launch(Some(&best))? == outcome,
            "unstable reduction, original retained"
        );
        r.input = best;
        self.save(&r)?;
        eprintln!(
            "{} reduced to {:?} in {} attempts",
            self.name, r.input, r.attempts
        );
        Ok(false)
    }
}
