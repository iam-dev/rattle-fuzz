use std::process::Command;

#[test]
fn generated_wrappers_accept_valid_inputs_and_refuse_malformed_cases() {
    let status = Command::new("bash")
        .arg("demo.sh")
        .env("RF", env!("CARGO_BIN_EXE_rf"))
        .args(["-n", "8"])
        .status()
        .unwrap();
    assert!(status.success());
}

#[test]
fn starter_long_campaign_uses_scaled_budget() {
    let status = Command::new("bash")
        .arg("demo.sh")
        .env("RF", env!("CARGO_BIN_EXE_rf"))
        .args(["fuzz", "--match", "division", "-n", "2500", "-s", "42"])
        .status()
        .unwrap();
    assert!(status.success());
}

#[test]
fn generated_reply_follows_unterminated_print() {
    use std::fs;
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    let rf = env!("CARGO_BIN_EXE_rf");
    assert!(
        Command::new(rf)
            .arg("init")
            .current_dir(p)
            .status()
            .unwrap()
            .success()
    );
    let generated = fs::read_to_string(p.join("src/rf_generated.rt"))
        .unwrap()
        .replace("#[test]", "pub");
    let props = fs::read_to_string(p.join("src/properties.rt")).unwrap();
    let host = format!(
        r#"
fn midpoint(_:u8,_:u8)->u8 {{ print!("partial"); 255 }}
mod properties {{ {props} }}
mod rf_generated {{ {generated} }}
fn main() {{ std::process::exit(50 + rf_generated::average() as i32); }}
"#
    );
    fs::write(p.join("host.rs"), host).unwrap();
    fs::write(
        p.join("test-list"),
        "0000000000000001 demo::rf_generated::average\n",
    )
    .unwrap();
    let compiled = Command::new("rustc")
        .args(["--edition", "2024", "host.rs", "-o", "demo_test_harness"])
        .current_dir(p)
        .output()
        .unwrap();
    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let out = Command::new(rf)
        .current_dir(p)
        .args(["fuzz", "--match", "average", "-n", "1", "-v"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stderr).contains("partial"));
}
