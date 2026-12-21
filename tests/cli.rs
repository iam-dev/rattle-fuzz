use serde_json::{Value, json};
use std::{fs, os::unix::fs::PermissionsExt, path::Path, process::Command};
fn run(dir: &Path, args: &[&str], code: i32) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_rf"))
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(out.status.code(), Some(code), "{args:?} {text}");
    text
}
fn init() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    run(d.path(), &["init"], 0);
    assert!(d.path().join("rf.json").exists());
    d
}
fn read(p: &Path) -> Value {
    serde_json::from_slice(&fs::read(p).unwrap()).unwrap()
}
#[test]
fn starter() {
    let d = init();
    let p = d.path();
    let w = fs::read_to_string(p.join("src/rf_generated.rt")).unwrap();
    for needle in [
        "#[test]",
        "fn average()",
        "rf1",
        "RF1 stack fail",
        "parse::<u8>",
        "super::properties::division",
    ] {
        assert!(w.contains(needle), "{needle}");
    }
    fs::write(p.join("src/lib.rt"), "custom").unwrap();
    run(p, &["init"], 2);
    assert_eq!(fs::read_to_string(p.join("src/lib.rt")).unwrap(), "custom");
}
#[test]
fn invalid_manifest() {
    let d = init();
    let p = d.path();
    let path = p.join("rf.json");
    let original = read(&path);
    for (key, value) in [
        ("args", json!([])),
        ("args", json!([{"type":"u8","max":256}])),
        ("name", json!("bad/../name")),
        ("fixtures", json!([[999, 0]])),
        ("smoke", json!([])),
    ] {
        let mut m = original.clone();
        m["properties"][0][key] = value;
        fs::write(&path, m.to_string()).unwrap();
        run(p, &["generate"], 2);
    }
}
const LIST: &str = "0000000000000001 demo::rf_generated::average\n0000000000000002 demo::rf_generated::division\n0000000000000003 demo::rf_generated::stack\n";
fn setup(mode: &str) -> tempfile::TempDir {
    let d = init();
    let p = d.path();
    let bin = p.join("demo_test_harness");
    fs::write(&bin, include_str!("harness.sh")).unwrap();
    fs::set_permissions(bin, fs::Permissions::from_mode(0o755)).unwrap();
    fs::write(p.join("test-list"), LIST).unwrap();
    fs::write(p.join("mode"), mode).unwrap();
    d
}
fn calls(p: &Path) -> String {
    fs::read_to_string(p.join("calls")).unwrap()
}
#[test]
fn suites() {
    let d = setup("ok");
    let p = d.path();
    let out = run(p, &["-n", "3", "-s", "42"], 0);
    assert!(out.contains("division: 3 accepted, 1 rejected"), "{out}");
    let log = calls(p);
    assert_eq!(log.lines().count(), 13);
    assert!(log.contains("0000000000000003 rf1\n"));
    assert!(log.contains("0000000000000001 rf1 255 255"));
}
#[test]
fn repeatable() {
    let a = setup("ok");
    let b = setup("ok");
    for d in [&a, &b] {
        run(
            d.path(),
            &["fuzz", "-n", "12", "-s", "42", "--match", "average"],
            0,
        );
    }
    assert_eq!(calls(a.path()), calls(b.path()));
    assert_eq!(calls(a.path()).lines().count(), 12);
}
#[test]
fn malformed() {
    for mode in ["missing", "duplicate", "wrong", "status"] {
        let d = setup(mode);
        assert!(run(d.path(), &["fuzz", "-n", "1"], 2).contains("protocol"));
    }
}
#[test]
fn rejects() {
    let d = setup("reject");
    run(d.path(), &["fuzz", "--max-rejects", "2"], 2);
    assert_eq!(calls(d.path()).lines().count(), 3);
}
#[test]
fn discovery() {
    let d = setup("ok");
    let p = d.path();
    for list in [
        LIST.replace("average", "average ignored"),
        LIST.replace("average", "average panics"),
        LIST.repeat(2),
        LIST.replace("0000000000000001", "x"),
    ] {
        fs::write(p.join("test-list"), list).unwrap();
        run(p, &["test"], 2);
    }
}
fn record(p: &Path, name: &str) -> std::path::PathBuf {
    p.join(format!(".rf/failures/{name}.json"))
}
#[test]
fn shrink_and_replay() {
    let d = setup("buggy");
    let p = d.path();
    run(p, &["fuzz", "-n", "1"], 1);
    let path = record(p, "average");
    let fail = read(&path);
    assert_eq!(fail["original"], json!([255, 255]));
    assert_eq!(fail["input"], json!([1, 1]));
    fs::write(p.join("test-list"), LIST.replacen("0001 ", "0004 ", 1)).unwrap();
    fs::write(p.join("mode"), "ok").unwrap();
    let bin = p.join("demo_test_harness");
    fs::write(&bin, format!("{}\n# rebuilt", include_str!("harness.sh"))).unwrap();
    let out = run(p, &["replay"], 0);
    assert!(out.contains("binary changed"));
    assert!(calls(p).ends_with("0000000000000004 rf1 1 1\n"));
    fs::write(p.join("mode"), "reject").unwrap();
    run(p, &["replay"], 2);
    assert_eq!(read(&path), fail);
}
#[test]
fn vector_reduction() {
    let d = setup("buggy");
    let p = d.path();
    run(p, &["invariant", "-n", "1"], 1);
    assert_eq!(read(&record(p, "stack"))["input"], json!([1, 0]));
}
#[test]
fn schema_drift() {
    let d = setup("buggy");
    let p = d.path();
    run(p, &["fuzz", "-n", "1"], 1);
    let path = p.join("rf.json");
    let mut m = read(&path);
    m["properties"][0]["args"][0]["type"] = json!("u16");
    fs::write(path, m.to_string()).unwrap();
    assert!(run(p, &["replay"], 2).contains("schema"));
}
#[test]
fn preserve_original() {
    for mode in ["unstable", "timeout", "signal"] {
        let d = setup(mode);
        let p = d.path();
        let code = if mode == "unstable" { 2 } else { 1 };
        run(p, &["fuzz", "--timeout-ms", "100", "-n", "1"], code);
        let f = read(&record(p, "average"));
        assert_eq!(f["input"], json!([255, 255]));
        assert_eq!(calls(p).lines().count(), 2);
    }
}
#[test]
fn no_fresh_replay() {
    let d = setup("ok");
    run(d.path(), &["replay"], 0);
    assert!(!d.path().join("calls").exists());
}
#[test]
fn ordinary_tests_run_without_campaign_arguments() {
    let d = setup("ok");
    let p = d.path();
    fs::write(
        p.join("test-list"),
        format!("{LIST}0000000000000004 demo::basic\n"),
    )
    .unwrap();
    run(p, &["test", "--match", "basic"], 0);
    assert_eq!(calls(p), "0000000000000004\n");
}
#[test]
fn bounded_and_wide() {
    let d = setup("ok");
    let p = d.path();
    let path = p.join("rf.json");
    let mut m = read(&path);
    let a = &mut m["properties"][0];
    a["args"] =
        json!([{"type":"u64","min":18446744073709551614u64},{"type":"u16","min":4,"max":4}]);
    a["fixtures"] = json!([]);
    a["smoke"] = json!([18446744073709551615u64, 4]);
    fs::write(&path, m.to_string()).unwrap();
    run(p, &["fuzz", "--match", "average", "-n", "20"], 0);
    for line in calls(p).lines() {
        assert!(
            line.ends_with("18446744073709551614 4") || line.ends_with("18446744073709551615 4")
        )
    }
}
#[test]
fn validate_unit_annotations() {
    let d = setup("ok");
    let p = d.path();
    for (suffix, code) in [
        ("ignored", 0),
        ("panics", 0),
        ("panics deadbeef", 0),
        ("typo", 2),
        ("ignored extra", 2),
        ("panics x", 2),
        ("panics abc", 2),
    ] {
        fs::write(
            p.join("test-list"),
            format!("{LIST}0000000000000004 demo::basic {suffix}\n"),
        )
        .unwrap();
        run(p, &["test"], code);
    }
}
