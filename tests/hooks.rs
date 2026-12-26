use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};

#[test]
fn claude_updates_only_its_managed_command_and_captures_in_the_config_dir() {
    let project = tempfile::tempdir().unwrap();
    let config = project.path().join(".claude/settings.local.json");
    fs::create_dir(config.parent().unwrap()).unwrap();
    let original = json!({
        "permissions": {"allow": ["Bash(git status)"]},
        "hooks": {
            "PreToolUse": [{"hooks": [{"type": "command", "command": "other-tool"}]}],
            "UserPromptSubmit": [{"hooks": [
                {"type": "command", "command": "keeptabs capture"},
                {"type": "command", "command": "/opt/custom/prompt-recorder", "args": ["capture"], "statusMessage": "Keeptabs: capture first prompt"},
                {"type": "command", "command": "/opt/custom/prompt-recorder", "args": ["capture", "--managed-hook", "claude", "--project-dir", "${CLAUDE_PROJECT_DIR}"]}
            ]}]
        }
    });
    write_json(&config, &original);
    let run = |action| {
        cli(project.path())
            .args(["hooks", action, "claude"])
            .output()
            .unwrap()
    };
    assert_ok(run("install"));
    let bytes = fs::read(&config).unwrap();
    assert_ok(run("install"));
    assert_eq!(fs::read(&config).unwrap(), bytes);

    let mut legacy = read_json(&config);
    let old_command = &mut legacy["hooks"]["UserPromptSubmit"][1]["hooks"][0];
    old_command["command"] = json!(env!("CARGO_BIN_EXE_keeptabs"));
    old_command["args"] = json!([
        "capture",
        "--managed-hook",
        "claude",
        "--project-dir",
        "${CLAUDE_PROJECT_DIR}"
    ]);
    old_command.as_object_mut().unwrap().remove("statusMessage");
    old_command.as_object_mut().unwrap().remove("async");
    write_json(&config, &legacy);
    assert_ok(run("install"));
    assert_eq!(fs::read(&config).unwrap(), bytes);

    let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
    let groups = settings["hooks"]["UserPromptSubmit"]
        .as_array_mut()
        .unwrap();
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0], original["hooks"]["UserPromptSubmit"][0]);
    let command = &groups[1]["hooks"][0];
    assert_eq!(command["command"], "keeptabs");
    assert_eq!(command["args"], json!(["capture"]));
    assert_eq!(command["async"], true);
    let args = command["args"]
        .as_array()
        .unwrap()
        .iter()
        .map(|arg| arg.as_str().unwrap());
    let elsewhere = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let mut hook = cli(elsewhere.path());
    hook.env("HOME", home.path())
        .env("USERPROFILE", home.path())
        .env("CLAUDE_PROJECT_DIR", project.path())
        .args(args)
        .arg("--project-dir")
        .arg(project.path());
    let payload = json!({
        "session_id": "claude-session",
        "hook_event_name": "UserPromptSubmit",
        "prompt": "First Claude prompt",
        "cwd": elsewhere.path(),
    });
    assert_ok(with_stdin(hook, &payload));
    let record = home
        .path()
        .join(".config/keeptabs/captures/claude-session.jsonl");
    assert_eq!(read_json(&record), payload);
    assert!(!project.path().join(".tabs").exists());
    assert!(!elsewhere.path().join(".tabs").exists());

    let sibling = json!({"type": "command", "command": "another-prompt-hook"});
    groups[1]["hooks"]
        .as_array_mut()
        .unwrap()
        .push(sibling.clone());
    write_json(&config, &settings);
    assert_ok(run("uninstall"));
    let mut expected = original;
    expected["hooks"]["UserPromptSubmit"]
        .as_array_mut()
        .unwrap()
        .push(json!({"hooks": [sibling]}));
    assert_eq!(read_json(&config), expected);
    let bytes = fs::read(&config).unwrap();
    assert_ok(run("uninstall"));
    assert_eq!(fs::read(&config).unwrap(), bytes);
    assert_eq!(read_json(&record), payload);
}

#[test]
fn claude_leaves_malformed_settings_untouched() {
    let project = tempfile::tempdir().unwrap();
    let config = project.path().join(".claude/settings.local.json");
    fs::create_dir(config.parent().unwrap()).unwrap();
    for malformed in [
        r#"{"secret": "private-value", BAD!}"#,
        r#"{"hooks":{"UserPromptSubmit":[{"hooks":"private-value"}]}}"#,
        r#"{"hooks":{"UserPromptSubmit":[{"hooks":[null]}]}}"#,
        r#"{"hooks":{"UserPromptSubmit":[{"hooks":[{"type":"command"}]}]}}"#,
    ] {
        fs::write(&config, malformed).unwrap();
        for action in ["install", "uninstall"] {
            let output = cli(project.path())
                .args(["hooks", action, "claude"])
                .output()
                .unwrap();
            assert!(!output.status.success(), "{output:?}");
            assert!(!String::from_utf8_lossy(&output.stderr).contains("private-value"));
            assert_eq!(fs::read_to_string(&config).unwrap(), malformed);
        }
    }
}

#[test]
fn global_hooks_respect_each_hosts_config_directory_override() {
    let project = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let claude = home.path().join("custom claude");
    let pi = home.path().join("custom pi");
    let configured = |action, host, global| {
        let mut cmd = cli(project.path());
        cmd.env("HOME", home.path())
            .env("USERPROFILE", home.path())
            .env("CLAUDE_CONFIG_DIR", &claude)
            .env("PI_CODING_AGENT_DIR", &pi)
            .args(["hooks", action, host]);
        if global {
            cmd.arg("--global");
        }
        cmd.output().unwrap()
    };
    assert_ok(configured("install", "claude", true));
    assert_ok(configured("install", "pi", true));
    assert_ok(configured("install", "claude", false));
    assert_ok(configured("install", "pi", false));
    let claude_settings = claude.join("settings.json");
    let pi_extension = pi.join("extensions/keeptabs-capture.ts");
    let project_claude = project.path().join(".claude/settings.local.json");
    let project_pi = project.path().join(".pi/extensions/keeptabs-capture.ts");
    assert!(claude_settings.is_file() && pi_extension.is_file());
    assert!(project_claude.is_file() && project_pi.is_file());
    assert!(!home.path().join(".claude").exists());
    assert!(!home.path().join(".pi").exists());

    assert_ok(configured("uninstall", "claude", true));
    assert_ok(configured("uninstall", "pi", true));
    assert_eq!(read_json(&claude_settings), json!({"hooks": {}}));
    assert!(!pi_extension.exists());
    assert!(project_claude.is_file() && project_pi.is_file());
}

#[test]
fn global_hooks_default_to_the_hosts_user_config_directories() {
    let project = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    for (host, file) in [
        ("claude", ".claude/settings.json"),
        ("pi", ".pi/agent/extensions/keeptabs-capture.ts"),
    ] {
        let output = cli(project.path())
            .env("HOME", home.path())
            .env("USERPROFILE", home.path())
            .env_remove("CLAUDE_CONFIG_DIR")
            .env_remove("PI_CODING_AGENT_DIR")
            .args(["hooks", "install", host, "--global"])
            .output()
            .unwrap();
        assert_ok(output);
        assert!(home.path().join(file).is_file());
    }
    assert!(!project.path().join(".claude").exists());
    assert!(!project.path().join(".pi").exists());
}

#[test]
fn pi_uninstall_only_removes_the_unmodified_generated_extension() {
    let project = tempfile::tempdir().unwrap();
    let extension = project.path().join(".pi/extensions/keeptabs-capture.ts");
    let run = |action| {
        cli(project.path())
            .args(["hooks", action, "pi"])
            .output()
            .unwrap()
    };
    assert_ok(run("uninstall"));
    assert!(!extension.parent().unwrap().exists());
    assert_ok(run("install"));
    let generated = fs::read_to_string(&extension).unwrap();
    assert!(generated.contains("spawn(\"keeptabs\", [\"capture\"],"));
    assert!(!generated.contains(env!("CARGO_BIN_EXE_keeptabs")));
    let original = include_str!("../src/hooks/keeptabs-capture-v0.txt");
    fs::write(&extension, original).unwrap();
    assert_ok(run("install"));
    assert_eq!(fs::read_to_string(&extension).unwrap(), generated);

    let (marker, body) = original.split_once('\n').unwrap();
    let executable = serde_json::to_string(env!("CARGO_BIN_EXE_keeptabs")).unwrap();
    let legacy = format!(
        "{marker}\nconst executable = {executable};\n{}",
        body.replace(
            "spawn(\"keeptabs\", [\"capture\"],",
            "spawn(executable, [\"capture\", \"--managed-hook\", \"pi\"],",
        )
    );
    fs::write(&extension, legacy).unwrap();
    assert_ok(run("install"));
    assert_ok(run("install"));
    assert_eq!(fs::read_to_string(&extension).unwrap(), generated);
    let sibling = extension.with_file_name("unrelated.ts");
    fs::write(&sibling, "// unrelated extension\n").unwrap();
    for conflict in [
        "// custom extension\n".to_owned(),
        format!("{generated}\n// user edit\n"),
    ] {
        fs::write(&extension, &conflict).unwrap();
        assert!(!run("install").status.success());
        assert!(!run("uninstall").status.success());
        assert_eq!(fs::read_to_string(&extension).unwrap(), conflict);
    }
    fs::write(&extension, generated).unwrap();
    assert_ok(run("uninstall"));
    assert_ok(run("uninstall"));
    assert!(!extension.exists());
    assert!(sibling.is_file());
}

#[test]
fn pi_capture_validates_its_event_and_keeps_the_first_prompt() {
    let project = tempfile::tempdir().unwrap();
    let mut payload = json!({"host": "pi", "event": "input", "session_id": "pi-session", "prompt": "First Pi prompt"});
    let capture = |payload: &Value| {
        let mut cmd = cli(project.path());
        cmd.arg("capture");
        with_stdin(cmd, payload)
    };
    assert!(!capture(&json!({"host": "pi", "event": "session_start", "session_id": "pi-session", "prompt": "Wrong event"})).status.success());
    assert_ok(capture(&payload));
    let record = project
        .path()
        .join(".config/keeptabs/captures/pi-session.jsonl");
    assert_eq!(read_json(&record), payload);
    payload["prompt"] = json!("Later prompt");
    assert_ok(capture(&payload));
    assert_eq!(read_json(&record)["prompt"], "First Pi prompt");
}

#[test]
fn install_requires_keeptabs_on_path_but_uninstall_does_not() {
    let project = tempfile::tempdir().unwrap();
    let empty_path = tempfile::tempdir().unwrap();
    for (host, config_dir) in [("claude", ".claude"), ("pi", ".pi")] {
        let output = cli(project.path())
            .env("PATH", empty_path.path())
            .args(["hooks", "install", host])
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("keeptabs is not executable on PATH")
        );
        assert!(!project.path().join(config_dir).exists());

        assert_ok(
            cli(project.path())
                .args(["hooks", "install", host])
                .output()
                .unwrap(),
        );
        assert_ok(
            cli(project.path())
                .env_remove("PATH")
                .args(["hooks", "uninstall", host])
                .output()
                .unwrap(),
        );
    }
    assert!(
        !project
            .path()
            .join(".pi/extensions/keeptabs-capture.ts")
            .exists()
    );
    assert_eq!(
        read_json(&project.path().join(".claude/settings.local.json")),
        json!({"hooks": {}})
    );
}

fn cli(dir: &Path) -> Command {
    let binary = Path::new(env!("CARGO_BIN_EXE_keeptabs"));
    let mut command = Command::new(binary);
    command
        .current_dir(dir)
        .env("HOME", dir)
        .env("USERPROFILE", dir)
        .env("PATH", binary.parent().unwrap());
    command
}

fn with_stdin(mut command: Command, payload: &Value) -> Output {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(payload.to_string().as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn assert_ok(output: Output) {
    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
}

fn write_json(path: &Path, value: &Value) {
    fs::write(path, serde_json::to_vec_pretty(value).unwrap()).unwrap();
}

fn read_json(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}
