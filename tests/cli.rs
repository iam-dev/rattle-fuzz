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
    fs::copy(p.join("src/rf_generated.rt"), p.join("built.rt")).unwrap();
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
    run(p, &["generate"], 0);
    fs::copy(p.join("src/rf_generated.rt"), p.join("built.rt")).unwrap();
    assert!(run(p, &["replay"], 2).contains("incompatible property or schema"));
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
    assert!(run(d.path(), &["replay"], 0).contains("no saved cases"));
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
    run(p, &["generate"], 0);
    fs::copy(p.join("src/rf_generated.rt"), p.join("built.rt")).unwrap();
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
#[test]
fn source_policy() {
    let d = init();
    let p = d.path();
    let generated = p.join("src/rf_generated.rt");
    fs::set_permissions(p.join("src/lib.rt"), fs::Permissions::from_mode(0o640)).unwrap();
    run(p, &["generate"], 0);
    assert_eq!(
        generated.metadata().unwrap().permissions().mode() & 0o777,
        0o640
    );
    let text = fs::read_to_string(generated).unwrap();
    assert!(!text.contains("x0 < 0") && !text.contains("x1 > 255"));
    let path = p.join("rf.json");
    let mut m = read(&path);
    for kw in ["fn", "match", "requires", "ghost", "Self", "gen"] {
        m["properties"][0]["name"] = json!(kw);
        fs::write(&path, m.to_string()).unwrap();
        run(p, &["generate"], 2);
    }
}
#[test]
fn diagnostic() {
    let d = setup("missing");
    let p = d.path();
    let out = run(p, &["fuzz", "-s", "87"], 2);
    for field in ["average", "255, 255", "87", "protocol"] {
        assert!(out.contains(field), "{out}")
    }
    let diag = read(&p.join(".rf/diagnostics/average.json"));
    assert_eq!(diag["seed"], 87);
    assert_eq!(diag["input"], json!([255, 255]));
    assert!(!record(p, "average").exists());
}
#[test]
fn replay_equivalent_and_clean() {
    let d = setup("buggy");
    let p = d.path();
    run(p, &["fuzz", "--shrink-limit", "0"], 1);
    let r = record(p, "average");
    assert_eq!(read(&r)["attempts"], 0);
    assert_eq!(r.metadata().unwrap().permissions().mode() & 0o077, 0);
    let path = p.join("rf.json");
    let mut m = read(&path);
    m["properties"][0]["args"][0]["max"] = json!(255);
    fs::write(&path, m.to_string()).unwrap();
    fs::write(p.join("mode"), "ok").unwrap();
    run(p, &["replay"], 0);
    assert!(r.exists());
    run(p, &["clean", "--match", "stack"], 0);
    assert!(r.exists());
    run(p, &["clean", "--match", "average"], 0);
    assert!(!r.exists());
}
#[test]
fn unstable_marked() {
    let d = setup("unstable");
    let p = d.path();
    run(p, &["fuzz"], 2);
    assert_eq!(read(&record(p, "average"))["state"], "unstable");
}
fn script(p: &Path, body: &str) {
    fs::copy(p.join("src/rf_generated.rt"), p.join("built.rt")).unwrap();
    fs::write(p.join("probe.sh"), include_str!("harness.sh")).unwrap();
    fs::write(
        p.join("demo_test_harness"),
        format!("#!/bin/bash\nif [[ $2 == rf-check ]]; then source probe.sh \"$@\"; fi\n{body}\n"),
    )
    .unwrap()
}
#[test]
fn smoke_output() {
    let d = setup("ok");
    let p = d.path();
    script(p, "echo smoke_detail; exit 51");
    assert!(run(p, &["test"], 1).contains("smoke_detail"));
}
#[test]
fn output_limit() {
    let d = setup("ok");
    let p = d.path();
    script(
        p,
        "head -c 1100000 /dev/zero; sleep .3; touch escaped; exit 50",
    );
    assert!(run(p, &["fuzz"], 2).contains("1 MiB"));
    assert!(!p.join("escaped").exists());
}
#[test]
fn group_timeout() {
    let d = setup("ok");
    let p = d.path();
    script(p, "(sleep .5; touch escaped) >/dev/null 2>&1 & wait");
    run(p, &["fuzz", "--timeout-ms", "100"], 1);
    std::thread::sleep(std::time::Duration::from_millis(550));
    assert!(!p.join("escaped").exists());
}
#[test]
fn shrink_skips_reject_and_timeout() {
    let d = setup("ok");
    let p = d.path();
    script(
        p,
        r#"
if [[ $3 == 0 ]]; then echo "RF1 average reject"; exit 50; fi
if [[ $3 == 1 ]]; then sleep .5; fi
echo "RF1 average fail"; exit 51"#,
    );
    run(
        p,
        &["fuzz", "--timeout-ms", "100", "--shrink-limit", "2"],
        1,
    );
    let f = read(&record(p, "average"));
    assert_eq!(f["attempts"], 2);
    assert_eq!(f["input"], json!([255, 255]));
}
#[test]
fn review_group_on_signal() {
    let d = setup("ok");
    let p = d.path();
    script(
        p,
        "(sleep .4; touch escaped) >/dev/null 2>&1 & kill -TERM $$",
    );
    run(p, &["fuzz"], 1);
    std::thread::sleep(std::time::Duration::from_millis(550));
    assert!(!p.join("escaped").exists());
}
#[test]
fn review_binary_project() {
    let d = init();
    let p = d.path();
    fs::rename(p.join("src/lib.rt"), p.join("src/main.rt")).unwrap();
    run(p, &["generate"], 0);
}
#[test]
fn review_replay_seed() {
    let d = setup("buggy");
    let p = d.path();
    run(p, &["fuzz", "-s", "87"], 1);
    fs::write(p.join("mode"), "missing").unwrap();
    run(p, &["replay"], 2);
    assert_eq!(read(&p.join(".rf/diagnostics/average.json"))["seed"], 87);
}

#[test]
fn interrupts_stop_whole_group() {
    use rustix::process::{Pid, Signal, kill_process_group};
    use std::{os::unix::process::CommandExt, thread::sleep, time::Duration};
    for (signal, code) in [(Signal::INT, 130), (Signal::TERM, 143), (Signal::HUP, 129)] {
        let d = setup("ok");
        let p = d.path();
        script(
            p,
            "(sleep .6; touch descendant) & touch ready; sleep .6; touch leader; wait",
        );
        let mut rf = Command::new(env!("CARGO_BIN_EXE_rf"))
            .current_dir(p)
            .arg("fuzz")
            .process_group(0)
            .spawn()
            .unwrap();
        for _ in 0..200 {
            if p.join("ready").exists() {
                break;
            }
            sleep(Duration::from_millis(10));
        }
        assert!(p.join("ready").exists());
        kill_process_group(Pid::from_child(&rf), signal).unwrap();
        let status = rf.wait().unwrap();
        sleep(Duration::from_millis(750));
        assert!(!p.join("descendant").exists() && !p.join("leader").exists());
        assert_eq!(status.code(), Some(code));
        assert!(!record(p, "average").exists() && !p.join(".rf/diagnostics/average.json").exists());
    }
}
#[test]
fn inherited_pipes_preserve_leader_status() {
    let d = setup("ok");
    let p = d.path();
    script(
        p,
        "(sleep 1; touch escaped) & echo 'RF1 average pass'; exit 50",
    );
    run(
        p,
        &[
            "fuzz",
            "--match",
            "average",
            "-n",
            "1",
            "--timeout-ms",
            "300",
        ],
        0,
    );
    assert!(!record(p, "average").exists());
    std::thread::sleep(std::time::Duration::from_millis(1100));
    assert!(!p.join("escaped").exists());
}
#[test]
fn replay_displays_saved_state() {
    let d = setup("unstable");
    let p = d.path();
    run(p, &["fuzz"], 2);
    let file = record(p, "average");
    let mut data = read(&file);
    for state in ["unstable", "pending", "confirmed"] {
        data["state"] = json!(state);
        fs::write(&file, data.to_string()).unwrap();
        assert!(run(p, &["replay"], 0).contains(state));
    }
    data.as_object_mut().unwrap().remove("state");
    fs::write(&file, data.to_string()).unwrap();
    assert!(run(p, &["replay"], 0).contains("legacy"));
}
#[test]
fn clean_all_includes_retired_records() {
    let d = setup("buggy");
    let p = d.path();
    run(p, &["fuzz", "--shrink-limit", "0"], 1);
    let stale = record(p, "retired");
    fs::rename(record(p, "average"), &stale).unwrap();
    fs::create_dir_all(p.join(".rf/diagnostics")).unwrap();
    let diag = p.join(".rf/diagnostics/retired.json");
    fs::copy(&stale, &diag).unwrap();
    let other = p.join(".rf/diagnostics/notes.txt");
    fs::write(&other, "keep").unwrap();
    run(p, &["clean"], 0);
    run(p, &["clean", "--all", "--match", "average"], 2);
    run(p, &["--match", "average", "clean", "--all"], 2);
    assert!(stale.exists() && diag.exists());
    run(p, &["clean", "--all"], 0);
    assert!(!stale.exists() && !diag.exists() && other.exists());
}
#[test]
fn stderr_is_forwarded_before_exit() {
    use std::process::Stdio;
    let d = setup("ok");
    let p = d.path();
    script(
        p,
        "echo starting >&2; for i in {1..100}; do if test -f ack; then exit 50; fi; sleep .01; done; exit 51",
    );
    let log = p.join("log");
    let mut child = Command::new(env!("CARGO_BIN_EXE_rf"))
        .args(["test", "--match", "average"])
        .current_dir(p)
        .stderr(Stdio::from(fs::File::create(&log).unwrap()))
        .spawn()
        .unwrap();
    for _ in 0..200 {
        if fs::read_to_string(&log).unwrap().contains("starting") {
            fs::write(p.join("ack"), "").unwrap();
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(child.wait().unwrap().success());
}

fn stalled_reader(interrupt: bool) {
    use rustix::process::{Pid, Signal, kill_process};
    use std::{process::Stdio, thread::sleep, time::Duration};
    let d = setup("ok");
    let p = d.path();
    script(
        p,
        "head -c 524288 /dev/zero >&2 & touch ready; sleep .65; touch late; wait; exit 50",
    );
    let mut rf = Command::new(env!("CARGO_BIN_EXE_rf"))
        .current_dir(p)
        .args([
            "test",
            "--match",
            "average",
            "--timeout-ms",
            if interrupt { "5000" } else { "200" },
        ])
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    for _ in 0..200 {
        if p.join("ready").exists() {
            break;
        }
        sleep(Duration::from_millis(10));
    }
    assert!(p.join("ready").exists());
    sleep(Duration::from_millis(80));
    if interrupt {
        kill_process(Pid::from_child(&rf), Signal::INT).unwrap();
    }
    // Keep the pipe unread until after the harness would have made its side effect.
    sleep(Duration::from_millis(800));
    let finished = rf.try_wait().unwrap().is_some();
    let result = rf.wait_with_output().unwrap();
    assert!(finished, "rf was waiting for stderr");
    assert!(!p.join("late").exists());
    assert_eq!(result.status.code(), Some(if interrupt { 130 } else { 1 }));
}
#[test]
fn stalled_stderr_timeout() {
    stalled_reader(false)
}
#[test]
fn stalled_stderr_interrupt() {
    stalled_reader(true)
}

#[test]
fn cleanup_preflights_both_directories() {
    for args in [vec!["clean"], vec!["clean", "--all"]] {
        let d = setup("buggy");
        let p = d.path();
        run(p, &["fuzz", "--shrink-limit", "0"], 1);
        let file = record(p, "average");
        let original = fs::read(&file).unwrap();
        std::os::unix::fs::symlink(p, p.join(".rf/diagnostics")).unwrap();
        run(p, &args, 2);
        assert_eq!(fs::read(file).unwrap(), original);
    }
}

#[test]
fn starter_excludes_records_from_git() {
    for existing in ["", "*.bak\n# custom rule", "/.rf/\n"] {
        let d = tempfile::tempdir().unwrap();
        let p = d.path();
        let git = |args: &[&str]| {
            let result = Command::new("git")
                .current_dir(p)
                .args(args)
                .output()
                .unwrap();
            assert!(result.status.success());
            String::from_utf8(result.stdout).unwrap()
        };
        git(&["init", "-q"]);
        if !existing.is_empty() {
            fs::write(p.join(".gitignore"), existing).unwrap()
        }
        run(p, &["init"], 0);
        for kind in ["failures", "diagnostics"] {
            let dir = p.join(".rf").join(kind);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("average.json"), "{}").unwrap();
        }
        git(&["add", "."]);
        let staged = git(&["ls-files"]);
        assert!(
            staged.contains("rf.json") && !staged.contains(".rf/"),
            "{staged}"
        );
        let rules = fs::read_to_string(p.join(".gitignore")).unwrap();
        assert!(rules.starts_with(existing));
        assert_eq!(rules.lines().filter(|l| *l == "/.rf/").count(), 1);
    }
}

#[test]
fn stale_source_then_stale_binary() {
    let d = setup("ok");
    let p = d.path();
    let mut m = read(&p.join("rf.json"));
    m["properties"][1]["smoke"] = json!([42, 0]);
    fs::write(p.join("rf.json"), m.to_string()).unwrap();
    assert!(run(p, &["test"], 2).contains("rf generate"));
    run(p, &["generate"], 0);
    assert!(run(p, &["test"], 2).contains("rebuild"));
    assert!(!p.join("calls").exists());
}

#[test]
fn threshold_and_interrupted_shrink() {
    for error in [false, true] {
        let d = setup("ok");
        let p = d.path();
        let mut m = read(&p.join("rf.json"));
        m["properties"][0] = json!({"name":"average","args":[{"type":"u32"}],"smoke":[1],"fixtures":[[4294967295u64]]});
        fs::write(p.join("rf.json"), m.to_string()).unwrap();
        run(p, &["generate"], 0);
        if error {
            fs::write(p.join("interrupt"), "").unwrap();
        }
        script(
            p,
            r#"
if [[ -f interrupt && $3 -gt 1000000 && $3 -lt 2000000000 ]]; then exit 50; fi
if (( $3 >= 1000000 )); then echo 'RF1 average fail'; exit 51; fi
echo 'RF1 average pass'; exit 50"#,
        );
        let text = run(p, &["fuzz", "-n", "1"], 1);
        let r = read(&record(p, "average"));
        assert_eq!(r["state"], "confirmed");
        assert_eq!(r["original"], json!([4294967295u64]));
        if error {
            assert!(text.contains("reduction stopped") && text.contains("protocol"));
            assert!(!text.contains("reduced to"));
            assert!(p.join(".rf/diagnostics/average.json").exists());
            assert!(r["input"][0].as_u64().unwrap() < 4294967295);
        } else {
            assert_eq!(r["input"], json!([1000000]));
        }
    }
}

#[test]
fn campaign_stdout_verbose() {
    let d = setup("ok");
    script(d.path(), "echo detail; echo 'RF1 average pass'; exit 50");
    assert!(
        run(
            d.path(),
            &["fuzz", "--match", "average", "-n", "1", "-v"],
            0
        )
        .contains("detail")
    );
}

#[test]
fn closed_stdout_is_not_a_panic() {
    let d = setup("ok");
    let mut child = Command::new(env!("CARGO_BIN_EXE_rf"))
        .current_dir(d.path())
        .arg("test")
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    assert!(child.wait().unwrap().success());
}

#[test]
fn explicit_zero_reject_limit_wins() {
    let d = setup("reject");
    run(d.path(), &["fuzz", "-n", "10000", "--max-rejects", "0"], 2);
    assert_eq!(calls(d.path()).lines().count(), 1);
}

#[test]
fn probe_timeout_is_distinct_from_stale_build() {
    let d = setup("ok");
    fs::write(
        d.path().join("demo_test_harness"),
        "#!/bin/bash\nexec sleep 2\n",
    )
    .unwrap();
    let msg = run(d.path(), &["test", "--timeout-ms", "100"], 2);
    assert!(msg.contains("fingerprint check timed out"), "{msg}");
}

#[test]
fn flaky_improvement_is_skipped_and_shrinking_continues() {
    let d = setup("ok");
    let p = d.path();
    script(
        p,
        r#"
if [[ $3 == 0 && -e seen ]]; then echo 'RF1 average pass'; exit 50; fi
if [[ $3 == 0 ]]; then touch seen; fi
echo 'RF1 average fail'; exit 51"#,
    );
    let msg = run(p, &["fuzz", "--match", "average"], 1);
    assert!(msg.contains("skipped 1 unstable"));
    let saved = read(&record(p, "average"));
    assert_eq!(saved["input"], json!([1, 0]));
    assert_eq!(saved["original"], json!([255, 255]));
    assert_eq!(saved["state"], "confirmed");
}

fn build_config(p: &Path, cmd: Value) {
    let path = p.join("rf.json");
    let mut m = read(&path);
    m["build"] = cmd;
    fs::write(path, m.to_string()).unwrap();
}

#[test]
fn build_once_before_discovery_and_never_for_housekeeping() {
    let d = setup("ok");
    let p = d.path();
    fs::remove_file(p.join("test-list")).unwrap();
    fs::write(p.join("list.in"), LIST).unwrap();
    fs::write(
        p.join("compile.sh"),
        r#"set -eu
test "$1" = 'file with spaces; echo danger'
echo built >>builds
cp list.in test-list
"#,
    )
    .unwrap();
    build_config(
        p,
        json!(["bash", "compile.sh", "file with spaces; echo danger"]),
    );
    run(p, &["generate"], 0);
    run(p, &["clean"], 0);
    assert!(!p.join("builds").exists());
    for args in [
        &["-n", "1"][..],
        &["test"],
        &["fuzz", "-n", "1"],
        &["invariant", "-n", "1"],
        &["replay"],
    ] {
        run(p, args, 0);
    }
    assert_eq!(
        fs::read_to_string(p.join("builds")).unwrap(),
        "built\n".repeat(5)
    );
}

#[test]
fn build_failure_never_uses_old_harness() {
    let d = setup("ok");
    let p = d.path();
    assert!(run(p, &["test"], 0).contains("freshness"));
    fs::remove_file(p.join("calls")).unwrap();
    for cmd in [
        json!([]),
        json!([""]),
        json!("exit 0"),
        Value::Null,
        json!(["./missing"]),
        json!(["bash", "-c", "exit 9"]),
    ] {
        build_config(p, cmd);
        assert!(run(p, &["test"], 2).contains("build"));
        assert!(!p.join("calls").exists());
    }
}

#[test]
fn panic_shrink_matches_site_and_signal_and_replay() {
    let d = setup("ok");
    let p = d.path();
    script(
        p,
        r#"ulimit -c 0
line=42
if (( $3 < 100 )) || [[ -e changed ]]; then line=99; fi
echo "panicked at src/lib.rt:$line:7:" >&2
echo "bad value $3" >&2
if (( $3 >= 100 && $3 < 120 )); then kill -ABRT $$; fi
kill -ILL $$"#,
    );
    run(p, &["fuzz", "--match", "average"], 1);
    let r = read(&record(p, "average"));
    assert_eq!(r["input"], json!([120, 0]));
    assert!(r["outcome"].to_string().contains("src/lib.rt:42:7"));
    run(p, &["replay"], 1);
    fs::write(p.join("changed"), "").unwrap();
    let msg = run(p, &["replay"], 2);
    assert!(
        msg.contains("panic location changed")
            && msg.contains("src/lib.rt:42:7")
            && msg.contains("src/lib.rt:99:7"),
        "{msg}"
    );
}

#[test]
fn panic_without_location_needs_distinctive_message() {
    for (message, expected) in [
        ("panicked: count exceeded $3", json!([100, 0])),
        ("panicked: 123", json!([255, 255])),
        ("panicked: Box<dyn Any>", json!([255, 255])),
        ("plain debug", json!([255, 255])),
    ] {
        let d = setup("ok");
        let p = d.path();
        script(
            p,
            &format!(
                r#"ulimit -c 0
if (( $3 < 100 )); then echo 'RF1 average pass'; exit 50; fi
echo "{message}" >&2
kill -ILL $$"#
            ),
        );
        run(p, &["fuzz", "--match", "average"], 1);
        assert_eq!(read(&record(p, "average"))["input"], expected, "{message}");
    }
}

#[test]
fn build_interrupt_stops_group_before_discovery() {
    use rustix::process::{Pid, Signal, kill_process};
    use std::{thread::sleep, time::Duration};
    let d = setup("ok");
    let p = d.path();
    build_config(
        p,
        json!(["bash", "-c", "(sleep .7; touch late) & touch ready; wait"]),
    );
    let mut child = Command::new(env!("CARGO_BIN_EXE_rf"))
        .current_dir(p)
        .arg("test")
        .spawn()
        .unwrap();
    for _ in 0..200 {
        if p.join("ready").exists() {
            break;
        }
        sleep(Duration::from_millis(10));
    }
    assert!(p.join("ready").exists());
    kill_process(Pid::from_child(&child), Signal::TERM).unwrap();
    assert_eq!(child.wait().unwrap().code(), Some(143));
    sleep(Duration::from_millis(800));
    assert!(!p.join("late").exists() && !p.join("calls").exists());
}

#[test]
fn old_signal_record_replays_against_fingerprinted_panic() {
    let d = setup("ok");
    let p = d.path();
    script(p, "ulimit -c 0; kill -ILL $$");
    run(p, &["fuzz", "--match", "average"], 1);
    let r = read(&record(p, "average"));
    assert_eq!(r["outcome"], json!({"Signal":4}));
    assert_eq!(r["attempts"], 0);
    script(
        p,
        "ulimit -c 0; echo 'panicked at src/p.rt:7:1:' >&2; kill -ILL $$",
    );
    run(p, &["replay"], 1);
    assert_eq!(read(&record(p, "average")), r);
}

#[test]
fn ambiguous_panic_headers_do_not_shrink() {
    let d = setup("ok");
    let p = d.path();
    script(
        p,
        "ulimit -c 0; echo 'panicked at a.rt:3:4:' >&2; echo 'panicked at b.rt:2:1:' >&2; kill -ILL $$",
    );
    run(p, &["fuzz", "--match", "average"], 1);
    assert_eq!(read(&record(p, "average"))["attempts"], 0);
}

#[test]
fn build_logs_stay_off_stdout() {
    let d = setup("ok");
    build_config(d.path(), json!(["echo", "compiler output"]));
    let out = Command::new(env!("CARGO_BIN_EXE_rf"))
        .current_dir(d.path())
        .arg("test")
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(!String::from_utf8_lossy(&out.stdout).contains("compiler output"));
    assert!(String::from_utf8_lossy(&out.stderr).contains("compiler output"));
}

#[test]
fn verbose_removes_only_the_protocol_separator() {
    let d = setup("ok");
    script(
        d.path(),
        r#"printf 'first\n\nlast\n\nRF1 average pass\n'; exit 50"#,
    );
    let text = run(
        d.path(),
        &["fuzz", "--match", "average", "-n", "1", "-v"],
        0,
    );
    assert!(text.ends_with("first\n\nlast\n"), "{text:?}");
}

#[test]
fn shrink_limit_reports_retained_case() {
    let d = setup("buggy");
    let msg = run(d.path(), &["fuzz", "--shrink-limit", "1"], 1);
    assert!(
        msg.contains("shrink limit") && !msg.contains("reduced to"),
        "{msg}"
    );
}
