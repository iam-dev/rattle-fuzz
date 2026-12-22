use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::os::unix::fs::PermissionsExt;
use std::{collections::HashSet, fs, io::Write, path::PathBuf};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub crate_name: String,
    #[serde(default, deserialize_with = "build_args")]
    pub build: Option<Vec<String>>,
    pub harness: PathBuf,
    pub list: PathBuf,
    pub properties: Vec<Property>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Property {
    pub name: String,
    pub args: Vec<Arg>,
    pub smoke: Vec<u64>,
    #[serde(default)]
    pub fixtures: Vec<Vec<u64>>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[derive(Clone)]
pub struct Arg {
    #[serde(rename = "type")]
    pub ty: String,
    #[serde(default)]
    pub min: u64,
    pub max: Option<u64>,
    pub depth: Option<usize>,
}
impl Arg {
    pub fn max(&self) -> u64 {
        self.max.unwrap_or_else(|| self.limit())
    }
    pub fn limit(&self) -> u64 {
        match self.ty.as_str() {
            "u8" | "Vec<u8>" => 255,
            "u16" => 65535,
            "u32" => u32::MAX.into(),
            "u64" => u64::MAX,
            _ => 0,
        }
    }
}
fn ident(s: &str) -> bool {
    // Reserved by the pinned Rattle lexer (compiler/syntax/src/keyword.rt).
    const RESERVED: &str = "as break continue else ensures false fn if let loop mut pub requires return true use while Self abstract async await become box const crate do dyn enum extern final for gen ghost impl in macro match mod move override priv ref self static struct super trait try type typeof unsafe unsized virtual where yield";
    !RESERVED.split_whitespace().any(|kw| kw == s)
        && s.starts_with(|c: char| c.is_ascii_alphabetic())
        && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
}
impl Property {
    pub fn vector(&self) -> bool {
        self.args[0].depth.is_some()
    }
    pub fn valid(&self, v: &[u64]) -> bool {
        if let Some(depth) = self.args[0].depth {
            return v.len() <= depth && v.iter().all(|&x| x <= 255);
        }
        v.len() == self.args.len()
            && v.iter()
                .zip(&self.args)
                .all(|(&x, a)| (a.min..=a.max()).contains(&x))
    }
    fn check(&self) -> Result<()> {
        ensure!(
            ident(&self.name) && (1..=16).contains(&self.args.len()),
            "invalid name or arity"
        );
        for a in &self.args {
            if a.ty == "Vec<u8>" {
                ensure!(
                    self.args.len() == 1
                        && matches!(a.depth, Some(1..=1024))
                        && a.min == 0
                        && a.max.is_none(),
                    "expected a single bounded vector"
                )
            } else {
                ensure!(
                    a.depth.is_none() && a.limit() > 0 && a.min <= a.max() && a.max() <= a.limit(),
                    "invalid scalar type or range"
                )
            }
        }
        ensure!(
            self.valid(&self.smoke) && self.fixtures.iter().all(|x| self.valid(x)),
            "invalid smoke case or fixture"
        );
        Ok(())
    }
    fn template(&self) -> String {
        let name = &self.name;
        let mut parse = String::new();
        let mut params = vec![];
        if self.vector() {
            parse = format!(
                "    let mut actions = Vec::new();\n    for word in words {{\n        if actions.len() >= {} {{ return 1; }}\n        let value = match word.parse::<u8>() {{ Ok(x) => x, Err(_) => return 1 }};\n        if value.to_string() != word {{ return 1; }}\n        actions.push(value);\n    }}\n",
                self.args[0].depth.unwrap()
            );
            params.push("actions".to_owned());
        } else {
            for (i, a) in self.args.iter().enumerate() {
                let ty = &a.ty;
                parse += &format!(
                    "    let word = match words.next() {{ Some(w) => w, None => return 1 }};\n    let x{i} = match word.parse::<{ty}>() {{ Ok(x) => x, Err(_) => return 1 }};\n    if x{i}.to_string() != word"
                );
                if a.min > 0 {
                    parse += &format!(" || x{i} < {}", a.min);
                }
                if a.max() < a.limit() {
                    parse += &format!(" || x{i} > {}", a.max());
                }
                parse += " { return 1; }\n";
                params.push(format!("x{i}"));
            }
            parse += "    if words.next().is_some() { return 1; }\n";
        }
        let params = params.join(", ");
        let smoke = if self.vector() {
            format!("vec!{:?}", self.smoke)
        } else {
            self.smoke
                .iter()
                .map(u64::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        };
        format!(
            r#"
#[test]
fn {name}() -> u8 {{
    let mut words = std::env::args().skip(2);
    match words.next() {{
        None => return match super::properties::{name}({smoke}) {{ Some(true) => 0, _ => 1 }},
        Some(marker) if marker == "rf-check" => {{
            if words.next().is_some() {{ return 1; }}
            println!("RF1 {name} @HASH@");
            return 0;
        }},
        Some(marker) => if marker != "rf1" {{ return 1; }},
    }}
{parse}    match super::properties::{name}({params}) {{
        Some(true) => {{ println!("\nRF1 {name} pass"); 0 }}
        Some(false) => {{ println!("\nRF1 {name} fail"); 1 }}
        None => {{ println!("\nRF1 {name} reject"); 0 }}
    }}
}}
"#
        )
    }
    pub fn fingerprint(&self) -> String {
        use sha2::{Digest, Sha256};
        format!("{:x}", Sha256::digest(self.template()))
    }
    fn wrapper(&self) -> String {
        self.template().replace("@HASH@", &self.fingerprint())
    }
}
const GENERATED: &str = "src/rf_generated.rt";
const HEADER: &str = "// Generated by rf generate. Edit rf.json instead.\n";
fn build_args<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<Option<Vec<String>>, D::Error> {
    Vec::deserialize(d)
        .map(Some)
        .map_err(|e| serde::de::Error::custom(format!("invalid build command: {e}")))
}

impl Project {
    pub fn load() -> Result<Self> {
        let m: Self =
            serde_json::from_slice(&fs::read("rf.json").context("read rf.json (try rf init)")?)?;
        ensure!(
            ident(&m.crate_name) && !m.properties.is_empty(),
            "invalid crate or empty suite"
        );
        if let Some(argv) = &m.build {
            ensure!(
                argv.first().is_some_and(|s| !s.trim().is_empty())
                    && argv.iter().all(|s| !s.contains('\0')),
                "build requires a program and optional arguments"
            );
        }
        let mut names = HashSet::new();
        for p in &m.properties {
            p.check().with_context(|| p.name.clone())?;
            ensure!(names.insert(&p.name), "duplicate property {}", p.name)
        }
        Ok(m)
    }
    fn source(&self) -> String {
        let mut text = HEADER.to_owned();
        for p in &self.properties {
            text += &p.wrapper()
        }
        text
    }
    pub fn check_source(&self) -> Result<()> {
        let source = fs::read_to_string(GENERATED)
            .context("read generated wrappers; run rf generate and rebuild")?;
        ensure!(
            source == self.source(),
            "stale wrapper source or schema: run rf generate and rebuild"
        );
        Ok(())
    }
    pub fn generate(&self) -> Result<()> {
        let text = self.source();
        if std::path::Path::new(GENERATED).try_exists()? {
            ensure!(
                fs::read_to_string(GENERATED)?.starts_with(HEADER),
                "refusing to overwrite custom file"
            )
        }
        let mut file = tempfile::NamedTempFile::new_in("src")?;
        file.write_all(text.as_bytes())?;
        let source = ["src/lib.rt", "src/main.rt", GENERATED]
            .into_iter()
            .find(|f| std::path::Path::new(f).is_file())
            .unwrap_or("rf.json");
        let mode = fs::metadata(source)?.permissions().mode() & 0o666;
        file.as_file()
            .set_permissions(fs::Permissions::from_mode(mode))?;
        file.persist(GENERATED)?;
        Ok(())
    }
}
fn ignore_records() -> Result<()> {
    let path = std::path::Path::new(".gitignore");
    ensure!(
        !path.is_symlink(),
        "refusing to update a symlinked .gitignore"
    );
    if path.try_exists()? {
        ensure!(path.is_file(), ".gitignore must be a regular file");
        let rules = fs::read(path)?;
        if rules
            .split(|&c| c == b'\n')
            .rfind(|line| !line.is_empty())
            .is_some_and(|line| line == b"/.rf/" || line == b"/.rf/\r")
        {
            return Ok(());
        }
        let mut file = fs::OpenOptions::new().append(true).open(path)?;
        if !rules.is_empty() && !rules.ends_with(b"\n") {
            file.write_all(b"\n")?
        }
        file.write_all(b"/.rf/\n")?;
    } else {
        fs::File::create_new(path)?.write_all(b"/.rf/\n")?;
    }
    Ok(())
}

pub fn init() -> Result<()> {
    let files = [
        ("rf.json", include_str!("../templates/rf.json")),
        ("BUILD.bazel", include_str!("../templates/BUILD.bazel")),
        ("src/lib.rt", include_str!("../templates/lib.rt")),
        (
            "src/properties.rt",
            include_str!("../templates/properties.rt"),
        ),
    ];
    for path in files.iter().map(|x| x.0).chain([GENERATED]) {
        ensure!(
            !std::path::Path::new(path).try_exists()?,
            "{path} already exists"
        )
    }
    ignore_records()?;
    fs::create_dir_all("src")?;
    for (name, data) in files {
        fs::File::create_new(name)?.write_all(data.as_bytes())?
    }
    Project::load()?.generate()
}
