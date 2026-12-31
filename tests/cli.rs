#![cfg(all(unix, feature = "cli"))]
use std::{
    fs,
    io::Write,
    os::unix::fs::PermissionsExt,
    process::{Command, Stdio},
};
use tempfile::tempdir;

fn cli() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_f-audio"));
    cmd.env_clear().env("PATH", "/bin:/usr/bin");
    cmd
}

fn fake(dir: &std::path::Path) -> Command {
    let bin = dir.join("fake audio");
    fs::write(
        &bin,
        r#"#!/bin/sh
printf '%s\n' "$@" > args
case "$*" in
    *broken*) echo 'engine failed' >&2; exit 12;;
    *invalid*) echo 'not audio'; exit 0;;
esac
printf 'RIFF0000WAVE'
head -c 48 /dev/zero
"#,
    )
    .unwrap();
    fs::set_permissions(&bin, fs::Permissions::from_mode(0o755)).unwrap();
    let mut cmd = cli();
    cmd.current_dir(dir).env("F_AUDIO_CLI", bin);
    cmd
}

#[test]
fn local_overrides_and_stdin() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("local.gguf"), []).unwrap();
    let mut child = fake(dir.path())
        .env("F_AUDIO_VOICE", "af_heart")
        .args([
            "say",
            "--model-path",
            "local.gguf",
            "--voice",
            "hf_beta",
            "--language",
            "hi",
            "--speed",
            "1.2",
            "--threads",
            "2",
            "-o",
            "-",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all("नमस्ते $HOME\n".as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    assert!(out.stdout.starts_with(b"RIFF"));
    let args = fs::read_to_string(dir.path().join("args")).unwrap();
    assert!(args.ends_with("--voice-id\nhf_beta\n--language\nhi\n--speaking-rate\n1.2\n--threads\n2\n--text\nनमस्ते $HOME\n"));
}

#[test]
fn offline_cache_and_default_voice() {
    let dir = tempdir().unwrap();
    let models = dir.path().join("local-models/tts/kokoro-82m");
    fs::create_dir_all(&models).unwrap();
    fs::write(models.join("kokoro-82m-q8_0.gguf"), []).unwrap();
    assert!(
        fake(dir.path())
            .env("HOME", dir.path())
            .args(["say", "hello", "-o", "out.wav"])
            .status()
            .unwrap()
            .success()
    );
    assert!(dir.path().join("out.wav").is_file());
    let args = fs::read_to_string(dir.path().join("args")).unwrap();
    assert!(args.contains("--voice-id\naf_river(15)+hf_alpha(85)\n"));
    assert!(args.contains("--speaking-rate\n1.55\n"));
}

#[test]
fn failed_render_preserves_output() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("existing.wav");
    fs::write(&path, b"original").unwrap();
    for text in ["broken", "invalid", "  "] {
        let out = fake(dir.path())
            .args([
                "say",
                text,
                "--model-path",
                "fake audio",
                "-o",
                "existing.wav",
            ])
            .output()
            .unwrap();
        assert!(!out.status.success());
        assert_eq!(fs::read(&path).unwrap(), b"original");
    }
}

#[test]
fn raw_needs_no_model() {
    let dir = tempdir().unwrap();
    let out = fake(dir.path())
        .args(["raw", "--", "--family", "other", "broken"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(12));
    assert_eq!(
        fs::read_to_string(dir.path().join("args")).unwrap(),
        "--family\nother\nbroken\n"
    );
}

#[test]
fn invalid_model_fails_before_download() {
    let out = cli()
        .args(["install", "--model", "../bad"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("unknown model"));
}

#[test]
fn english_presets_expand_only_for_kokoro() {
    let dir = tempdir().unwrap();
    for (name, blend) in f_audio::PRESETS {
        let out = fake(dir.path())
            .args([
                "say",
                "test",
                "--voice",
                name,
                "--model-path",
                "fake audio",
                "-o",
                "-",
            ])
            .output()
            .unwrap();
        assert!(out.status.success());
        let args = fs::read_to_string(dir.path().join("args")).unwrap();
        assert!(args.contains(&format!("--voice-id\n{blend}\n")));
        assert_eq!(args.contains("phoneme_rules="), *name == "australian");
    }
    let config = f_audio::Config {
        family: "other".into(),
        voice: Some("american".into()),
        ..Default::default()
    };
    assert_eq!(config.voice_id(), Some("american"));
}

#[test]
fn copied_studio_preset_round_trips_and_explicit_speed_wins() {
    let dir = tempdir().unwrap();
    for (extra, speed) in [(vec![], "1.05"), (vec!["--speed", "0.8"], "0.8")] {
        let out = fake(dir.path())
            .args([
                "say",
                "train",
                "-v",
                "bf_lily(80)+hf_alpha(20)~au@1.05",
                "--model-path",
                "fake audio",
                "-o",
                "-",
            ])
            .args(extra)
            .output()
            .unwrap();
        assert!(out.status.success());
        let args = fs::read_to_string(dir.path().join("args")).unwrap();
        assert!(args.contains("--voice-id\nbf_lily(80)+hf_alpha(20)\n"));
        assert!(args.contains("--request-option\nphoneme_rules="));
        assert!(args.contains(&format!("--speaking-rate\n{speed}\n")));
    }
}
