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
        let output = cli(dir.path()).arg("run").output().unwrap();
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

    let output = cli(dir.path()).arg("run").output().unwrap();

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

#[test]
fn summarize_loads_the_selected_capture_and_requires_an_on_disk_prompt() {
    let dir = tempfile::tempdir().unwrap();
    let payload = json!({
        "session_id": "recorded-session",
        "hook_event_name": "UserPromptSubmit",
        "prompt": "Private prompt"
    });
    assert!(capture(dir.path(), &payload.to_string()).status.success());
    let log_path = dir.path().join(".tabs/stdout.log");
    fs::write(&log_path, "existing log\n").unwrap();

    let project = tempfile::tempdir().unwrap();
    let run = |session_id: &str| {
        cli(dir.path())
            .args(["summarize", session_id])
            .current_dir(project.path())
            .env("OPENROUTER_API_KEY", "")
            .output()
            .unwrap()
    };
    let assert_error = |output: Output, expected: &str| {
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(stderr.contains(expected), "{stderr}");
        assert!(!stderr.contains("Private prompt"));
    };

    assert_error(run("../escape"), "expected a valid session_id");
    assert_error(run("missing"), ".tabs/captures/missing.jsonl");
    assert_error(run("recorded-session"), "config/prompts/summarize.txt");
    let prompts = project.path().join("config/prompts");
    fs::create_dir_all(&prompts).unwrap();
    fs::write(prompts.join("summarize.txt"), " \n").unwrap();
    assert_error(run("recorded-session"), "summarize.txt is empty");
    fs::write(prompts.join("summarize.txt"), "Summarize in one sentence").unwrap();
    assert_error(
        run("recorded-session"),
        "OPENROUTER_API_KEY is missing or invalid",
    );
    assert_eq!(fs::read_to_string(log_path).unwrap(), "existing log\n");
}

#[test]
fn capture_uses_xdg_then_home_independently_of_the_project() {
    let project = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let xdg = home.path().join("xdg");
    let invoke = |cwd: &Path, xdg: Option<&Path>, session: &str, text: &str| {
        let mut command = cli(cwd);
        command
            .env_remove("KEEPTABS_CONFIG_DIR")
            .env("HOME", home.path())
            .env("USERPROFILE", home.path());
        if let Some(xdg) = xdg {
            command.env("XDG_CONFIG_HOME", xdg);
        } else {
            command.env_remove("XDG_CONFIG_HOME");
        }
        let input = json!({"session_id": session, "prompt": text, "host": "pi", "event": "input"});
        let output = capture_with(command, &input.to_string());
        assert!(output.status.success(), "{output:?}");
    };
    invoke(project.path(), Some(&xdg), "shared", "first");
    invoke(other.path(), Some(&xdg), "shared", "second");
    let shared = fs::read(xdg.join(".tabs/captures/shared.jsonl")).unwrap();
    assert_eq!(
        serde_json::from_slice::<Value>(&shared).unwrap()["prompt"],
        "first"
    );
    invoke(other.path(), None, "fallback", "home");
    assert!(
        home.path()
            .join(".config/.tabs/captures/fallback.jsonl")
            .is_file()
    );
    assert!(!project.path().join(".tabs").exists());
    assert!(!other.path().join(".tabs").exists());
}

fn cli(dir: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_keeptabs"));
    command
        .current_dir(dir)
        .env("KEEPTABS_CONFIG_DIR", dir.join(".tabs"));
    command
}

fn capture(dir: &Path, input: &str) -> Output {
    capture_with(cli(dir), input)
}

fn capture_with(mut command: Command, input: &str) -> Output {
    let mut child = command
        .arg("capture")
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
