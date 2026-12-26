use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};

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

#[test]
fn capture_keeps_only_the_first_full_payload_per_session() {
    let dir = tempfile::tempdir().unwrap();
    let first = json!({
        "session_id": "session-1",
        "hook_event_name": "UserPromptSubmit",
        "prompt": "first line\nsecond line",
        "cwd": "/not-the-capture-directory",
        "attachments": [{"type": "image", "file_path": "image.png"}]
    });
    let mut later = first.clone();
    later["prompt"] = json!("not the first prompt");
    let mut other = first.clone();
    other["session_id"] = json!("session-2");
    for payload in [&first, &later, &other] {
        let output = capture(dir.path(), &serde_json::to_string_pretty(payload).unwrap());
        assert!(output.status.success(), "{output:?}");
        assert!(output.stdout.is_empty());
        assert!(output.stderr.is_empty());
    }

    for payload in [first, other] {
        let session_id = payload["session_id"].as_str().unwrap();
        let record = fs::read_to_string(
            dir.path()
                .join(format!(".tabs/captures/{session_id}.jsonl")),
        )
        .unwrap();
        assert!(record.ends_with('\n'));
        assert_eq!(record.lines().count(), 1);
        assert_eq!(serde_json::from_str::<Value>(&record).unwrap(), payload);
    }
    assert!(!dir.path().join(".tabs/stdout.log").exists());
}

#[test]
fn capture_rejects_invalid_input_without_recording_or_echoing_it() {
    let dir = tempfile::tempdir().unwrap();
    for input in [
        r#"{"prompt":"PRIVATE_PROMPT""#,
        r#"{"session_id":"../escape","hook_event_name":"UserPromptSubmit","prompt":"PRIVATE_PROMPT"}"#,
        r#"{"session_id":"session-1","hook_event_name":"SessionStart","prompt":"PRIVATE_PROMPT"}"#,
        r#"{"session_id":"session-1","hook_event_name":"UserPromptSubmit"}"#,
    ] {
        let output = capture(dir.path(), input);
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        assert!(!String::from_utf8_lossy(&output.stderr).contains("PRIVATE_PROMPT"));
        assert!(!dir.path().join(".tabs").exists());
    }
}

fn capture(dir: &Path, input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_keeptabs"))
        .arg("capture")
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}
