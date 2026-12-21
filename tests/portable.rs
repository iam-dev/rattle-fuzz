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
