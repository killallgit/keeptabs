use std::fs;
use std::process::Command;

#[test]
fn run_prints_and_replaces_the_previous_log() {
    let dir = tempfile::tempdir().unwrap();
    let log_path = dir.path().join(".tabs/stdout.log");
    for _ in 0..2 {
        let output = Command::new(env!("CARGO_BIN_EXE_keeptabs"))
            .arg("run")
            .current_dir(dir.path())
            .output()
            .unwrap();
        assert!(output.status.success(), "{:?}", output);
        assert_eq!(output.stdout, b"[+] RUN\n");
        assert!(output.stderr.is_empty());
        let log = fs::read_to_string(&log_path).unwrap();
        assert_eq!(log.lines().count(), 1);
        assert!(log.ends_with("[+] RUN\n"));
    }
}

#[test]
fn run_rejects_invalid_dotenv_without_echoing_its_contents() {
    let dir = tempfile::tempdir().unwrap();
    let invalid_line = "TEST_SECRET without an equals sign";
    fs::write(dir.path().join(".env"), invalid_line).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_keeptabs"))
        .arg("run")
        .current_dir(dir.path())
        .output()
        .unwrap();

    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains(".env has an invalid line"));
    assert!(!stderr.contains("TEST_SECRET"));
    assert!(!dir.path().join(".tabs").exists());
}
