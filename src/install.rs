use crate::{Config, Error, Result};
use sha2::{Digest, Sha256};
use std::{
    env,
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use tempfile::{NamedTempFile, TempDir};

fn run(command: &mut Command) -> Result<()> {
    let tool = command.get_program().to_string_lossy().into_owned();
    let result = command
        .stdout(Stdio::null())
        .output()
        .map_err(|e| Error::Install(format!("cannot run {tool}: {e}")))?;
    if !result.status.success() {
        return Err(Error::Install(format!(
            "{tool} failed ({}): {}",
            result.status,
            String::from_utf8_lossy(&result.stderr).trim()
        )));
    }
    Ok(())
}

fn download(dir: &Path, url: &str, expected: &str) -> Result<NamedTempFile> {
    let mut tmp = NamedTempFile::new_in(dir)?;
    run(Command::new("curl")
        .args([
            "-q",
            "--proto",
            "=https",
            "-fsSL",
            "--retry",
            "2",
            "--connect-timeout",
            "20",
            "-o",
        ])
        .arg(tmp.path())
        .arg(url))?;
    let mut hash = Sha256::new();
    io::copy(&mut tmp, &mut hash)?;
    if format!("{:x}", hash.finalize()) != expected {
        return Err(Error::Install(format!("SHA-256 mismatch for {url}")));
    }
    Ok(tmp)
}

fn existing(file: &Path) -> Result<PathBuf> {
    if !file.is_file() {
        return Err(Error::Install(format!("missing file {}", file.display())));
    }
    Ok(file.canonicalize()?)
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

fn locked_root(config: &Config) -> Result<(PathBuf, File)> {
    let root = config
        .root
        .clone()
        .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join("local-models")))
        .ok_or_else(|| Error::Install("set HOME or Config.root".into()))?;
    fs::create_dir_all(&root)?;
    let lock = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(root.join(".f-audio.lock"))?;
    lock.lock()?;
    Ok((root, lock))
}

/// Prepare just the native CLI and its sibling libraries.
pub fn install_cli(config: &Config) -> Result<PathBuf> {
    if let Some(path) = &config.cli_path {
        return existing(path);
    }
    let (platform, hash) = release()?;
    let (root, _lock) = locked_root(config)?;
    let parent = root.join("audio.cpp").join(VERSION);
    let dir = parent.join(platform);
    let cli = dir.join("audiocpp_cli");
    if !dir.exists() {
        fs::create_dir_all(&parent)?;
        let work = TempDir::new_in(&parent)?;
        let url = format!(
            "https://github.com/0xShug0/audio.cpp/releases/download/{VERSION}/audio-{VERSION}-bin-{platform}.tar.gz"
        );
        let archive = download(&parent, &url, hash)?;
        run(Command::new("tar")
            .arg("-xzf")
            .arg(archive.path())
            .arg("-C")
            .arg(work.path()))?;
        existing(&work.path().join("audiocpp_cli"))?;
        fs::rename(work.path(), dir)?;
    }
    existing(&cli)
}

/// Return absolute paths to the executable and GGUF, downloading missing assets.
pub fn install(config: &Config) -> Result<(PathBuf, PathBuf)> {
    if let Some(path) = &config.model_path {
        let model = existing(path)?;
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
    let (root, _lock) = locked_root(config)?;
    let dir = root.join("tts/kokoro-82m");
    let filename = format!("kokoro-82m-{variant}.gguf");
    let model = dir.join(&filename);
    if !model.exists() {
        fs::create_dir_all(&dir)?;
        let url = format!(
            "https://huggingface.co/audio-cpp/audio.cpp-gguf/resolve/{REV}/Kokoro-82M-GGUF/{filename}"
        );
        download(&dir, &url, hash)?
            .persist(&model)
            .map_err(|e| e.error)?;
    }
    Ok((cli, existing(&model)?))
}
