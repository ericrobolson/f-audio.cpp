use crate::{Config, Error, Result};
use f_core::{
    artifacts::{Store, download, existing},
    process::run,
};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};
use tempfile::TempDir;

fn install_error(err: std::io::Error) -> Error {
    Error::Install(err.to_string())
}

const VERSION: &str = "v0.9.10-preview";
const REV: &str = "0dc9c9307387635eb7731ae879671026c6994824";

fn release() -> Result<(&'static str, &'static str)> {
    match (env::consts::OS, env::consts::ARCH) {
        ("linux", "x86_64") => Ok((
            "ubuntu-x64-cpu-portable",
            "b1ab60359ab20bfd9e0f7cbc2950405fbcdd878c81b8765e07fff6bba340dbaf",
        )),
        ("linux", "aarch64") => Ok((
            "ubuntu-arm64-cpu-portable",
            "3388a7813fa815331fa8990971f35399d0485384815afabf8d2c33f27b16ad22",
        )),
        ("macos", "x86_64") => Ok((
            "macos-x64-cpu",
            "6db4eb65a52fe9aa7cf38e826befdc16e6743e977214ca8319013cc4b323a4f4",
        )),
        ("macos", "aarch64") => Ok((
            "macos-arm64-metal",
            "090b762746f191343b185a98378f4c2c69d916f28d4a0cf5c943a90a6414fc9d",
        )),
        _ => Err(Error::Install("unsupported platform, set cli_path".into())),
    }
}

/// Prepare just the native CLI and its sibling libraries.
pub fn install_cli(config: &Config) -> Result<PathBuf> {
    if let Some(path) = &config.cli_path {
        return existing(path).map_err(install_error);
    }
    let (platform, hash) = release()?;
    let store = Store::lock(config.root.as_deref(), "f-audio")?;
    let parent = store.root().join("audio.cpp").join(VERSION);
    let dir = parent.join(platform);
    let cli = dir.join("audiocpp_cli");
    if !dir.exists() {
        fs::create_dir_all(&parent)?;
        let work = TempDir::new_in(&parent)?;
        let url = format!(
            "https://github.com/0xShug0/audio.cpp/releases/download/{VERSION}/audio-{VERSION}-bin-{platform}.tar.gz"
        );
        let archive = download(&parent, &url, hash).map_err(install_error)?;
        run(Command::new("tar")
            .arg("-xzf")
            .arg(archive.path())
            .arg("-C")
            .arg(work.path()))
        .map_err(install_error)?;
        existing(&work.path().join("audiocpp_cli")).map_err(install_error)?;
        fs::rename(work.path(), dir)?;
    }
    existing(&cli).map_err(install_error)
}

/// Return absolute paths to the executable and GGUF, downloading missing assets.
pub fn install(config: &Config) -> Result<(PathBuf, PathBuf)> {
    if let Some(path) = &config.model_path {
        let model = existing(path).map_err(install_error)?;
        return Ok((install_cli(config)?, model));
    }
    if config.family != "kokoro_tts" {
        return Err(Error::Install("other families require --model-path".into()));
    }
    let (variant, hash) = match config.model.as_str() {
        "kokoro-q8" => (
            "q8_0",
            "9a4ca6176460cdc8c7845b804c0bbe85a4791ee3ffff568a3fdadbb708c63f47",
        ),
        "kokoro-bf16" => (
            "bf16",
            "0d2c2afac39b0ff01fb20b5633a6a5543735e612942b3af571424502b9c2dfaa",
        ),
        "kokoro-multilingual" => (
            "multilingual-q8_0",
            "c6864b5b66e94c83b94c45ad71f6cd1a445f25db19cfc0e59de28c694424ab18",
        ),
        _ => {
            return Err(Error::Install(format!(
                "unknown model {}, choose kokoro-q8, kokoro-bf16, kokoro-multilingual or --model-path",
                config.model
            )));
        }
    };
    let cli = install_cli(config)?;
    let store = Store::lock(config.root.as_deref(), "f-audio")?;
    let filename = format!("kokoro-82m-{variant}.gguf");
    let url = format!(
        "https://huggingface.co/audio-cpp/audio.cpp-gguf/resolve/{REV}/Kokoro-82M-GGUF/{filename}"
    );
    let model = store
        .ensure(&Path::new("tts/kokoro-82m").join(filename), &url, hash)
        .map_err(install_error)?;
    Ok((cli, model))
}
