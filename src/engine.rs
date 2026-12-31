use crate::{Config, Error, Result, install};
use std::{path::PathBuf, process::Command};

#[derive(Clone, Debug)]
pub struct Client {
    config: Config,
    cli: PathBuf,
    model: PathBuf,
}

impl Client {
    pub fn new(config: Config) -> Result<Self> {
        if config
            .effective_speed()
            .is_some_and(|s| !s.is_finite() || s <= 0.)
            || config.threads == Some(0)
        {
            return Err(Error::Speech(
                "speed and threads must be positive and finite".into(),
            ));
        }
        let (cli, model) = install(&config)?;
        Ok(Self { config, cli, model })
    }

    /// Run one offline request and return a WAV in memory.
    pub fn synthesize(&self, text: &str) -> Result<Vec<u8>> {
        if text.trim().is_empty() {
            return Err(Error::Speech("empty input".into()));
        }
        let c = &self.config;
        let mut cmd = Command::new(&self.cli);
        cmd.args(["--task", "tts", "--family", &c.family, "--model"])
            .arg(&self.model)
            .args(["--backend", &c.backend, "--out", "-"]);
        if let Some(v) = c.voice_id() {
            cmd.args(["--voice-id", v]);
        }
        // Kokoro encodes FACE and PRICE as A and I. Approximate Australian
        // vowels with supported phonemes, keeping the British non-rhotic base.
        if c.australian() {
            cmd.args(["--request-option", r#"phoneme_rules=[{"pattern":"A","replacement":"ɛɪ"},{"pattern":"I","replacement":"ɑe"}]"#]);
        }
        if let Some(l) = &c.language {
            cmd.args(["--language", l]);
        }
        if let Some(s) = c.effective_speed() {
            cmd.arg("--speaking-rate").arg(s.to_string());
        }
        if let Some(n) = c.threads {
            cmd.arg("--threads").arg(n.to_string());
        }
        let result = cmd
            .args(["--text", text])
            .output()
            .map_err(|e| Error::Speech(format!("{}: {e}", self.cli.display())))?;
        let wav = result.stdout;
        if !result.status.success()
            || !wav.starts_with(b"RIFF")
            || wav.get(8..12) != Some(b"WAVE")
            || wav.len() <= 44
        {
            return Err(Error::Speech(format!(
                "audio.cpp failed to produce WAV ({}): {}",
                result.status,
                String::from_utf8_lossy(&result.stderr).trim()
            )));
        }
        Ok(wav)
    }
}
