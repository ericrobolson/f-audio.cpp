#![cfg(feature = "cli")]
use std::{fs, process::Command};

#[test]
fn shared_root_reuses_existing_models() {
    let root = tempfile::tempdir().unwrap();
    let model = root.path().join("tts/kokoro-82m/kokoro-82m-q8_0.gguf");
    fs::create_dir_all(model.parent().unwrap()).unwrap();
    fs::write(&model, "cached").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_f-audio"))
        .env_clear()
        .env("F_MODELS_DIR", root.path())
        .args(["install", "--cli-path", "Cargo.toml"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(
        String::from_utf8_lossy(&output.stdout).contains(model.to_str().unwrap()),
        "{output:?}"
    );
}
