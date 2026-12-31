//! Local text-to-speech with shared audio.cpp assets.
use std::path::PathBuf;

/// Paste a Voice Studio preset here to change the Kokoro fallback.
pub const DEFAULT_VOICE: &str = "af_river(15)+hf_alpha(85)@1.55";

/// English-first Kokoro blends. Weights control style, not accent strength.
pub const PRESETS: &[(&str, &str)] = &[
    ("alpha", "bf_emma(1)+hf_alpha(3)"),
    ("beta", "bf_emma(1)+hf_beta(3)"),
    ("american", "af_heart(3)+hf_alpha(2)"),
    ("british", "bf_isabella(3)+hf_beta(2)"),
    ("australian", "bf_lily(4)+hf_alpha(1)"),
    ("chinese", "af_bella(2)+zf_xiaobei(3)"),
];

#[derive(Clone, Debug)]
pub struct Config {
    pub root: Option<PathBuf>,
    pub cli_path: Option<PathBuf>,
    pub model_path: Option<PathBuf>,
    pub model: String,
    pub family: String,
    pub backend: String,
    pub threads: Option<usize>,
    pub voice: Option<String>,
    pub language: Option<String>,
    pub speed: Option<f32>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            root: None,
            cli_path: None,
            model_path: None,
            model: "kokoro-q8".into(),
            family: "kokoro_tts".into(),
            backend: "cpu".into(),
            threads: None,
            voice: None,
            language: None,
            speed: None,
        }
    }
}

impl Config {
    /// A studio preset consists of a voice or blend, optional ~au and optional @speed.
    pub fn preset(&self) -> Option<&str> {
        self.voice
            .as_deref()
            .or_else(|| (self.family == "kokoro_tts").then_some(DEFAULT_VOICE))
    }

    fn style(&self) -> &str {
        self.preset()
            .unwrap_or_default()
            .split('@')
            .next()
            .unwrap_or_default()
    }

    pub fn australian(&self) -> bool {
        self.family == "kokoro_tts"
            && (self.style() == "australian" || self.style().ends_with("~au"))
    }

    /// An explicit speed overrides the value encoded in a studio preset.
    pub fn effective_speed(&self) -> Option<f32> {
        self.speed.or_else(|| {
            if self.family != "kokoro_tts" {
                return None;
            }
            let (_, speed) = self.preset()?.split_once('@')?;
            Some(speed.parse().unwrap_or(f32::NAN))
        })
    }

    /// Only Kokoro receives the default voice.
    pub fn voice_id(&self) -> Option<&str> {
        if self.family != "kokoro_tts" {
            return self.voice.as_deref();
        }
        let voice = self.style().strip_suffix("~au").unwrap_or(self.style());
        Some(
            PRESETS
                .iter()
                .find(|(name, _)| *name == voice)
                .map_or(voice, |(_, blend)| *blend),
        )
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("installation failed: {0}")]
    Install(String),
    #[error("{0}")]
    Speech(String),
    #[cfg(feature = "async")]
    #[error("{0}")]
    Worker(#[from] tokio::task::JoinError),
}
pub type Result<T> = std::result::Result<T, Error>;

#[cfg(feature = "runtime")]
mod install;
#[cfg(feature = "runtime")]
pub use install::{install, install_cli};
#[cfg(feature = "runtime")]
mod engine;
#[cfg(feature = "sync")]
pub mod blocking {
    pub use crate::engine::Client;
}
#[cfg(feature = "async")]
mod client;
#[cfg(feature = "async")]
pub use client::Client;
