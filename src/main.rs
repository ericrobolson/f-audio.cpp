mod tui;
use clap::{Parser, Subcommand};
use f_audio::{Config, blocking::Client};
use std::{
    ffi::OsString,
    io::{self, IsTerminal, Write},
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Parser)]
#[command(
    version,
    about = "Local audio.cpp speech. No command opens the TUI or reads piped text."
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Action>,
    /// Shared installation directory (default ~/local-models).
    #[arg(long, global = true, env = "F_AUDIO_ROOT")]
    root: Option<PathBuf>,
    /// Use your own audiocpp_cli.
    #[arg(long, global = true, env = "F_AUDIO_CLI")]
    cli_path: Option<PathBuf>,
    /// kokoro-q8, kokoro-bf16 or kokoro-multilingual.
    #[arg(
        long,
        global = true,
        env = "F_AUDIO_MODEL",
        default_value = "kokoro-q8"
    )]
    model: String,
    /// Local GGUF instead of the managed model.
    #[arg(long, global = true, env = "F_AUDIO_MODEL_PATH")]
    model_path: Option<PathBuf>,
    #[arg(
        long,
        global = true,
        env = "F_AUDIO_FAMILY",
        default_value = "kokoro_tts"
    )]
    family: String,
    #[arg(long, global = true, env = "F_AUDIO_BACKEND", default_value = "cpu")]
    backend: String,
    #[arg(long, global = true, env = "F_AUDIO_THREADS")]
    threads: Option<usize>,
    /// Preset, voice ID or blend. See `voices` for choices. Omit for the crate default.
    #[arg(short, long, global = true, env = "F_AUDIO_VOICE")]
    voice: Option<String>,
    /// By default Kokoro infers the language from the first voice.
    #[arg(long, global = true, env = "F_AUDIO_LANGUAGE")]
    language: Option<String>,
    #[arg(long, global = true, env = "F_AUDIO_SPEED")]
    speed: Option<f32>,
    /// Save WAV instead of playing it. Use - for stdout.
    #[arg(short, long, global = true)]
    output: Option<PathBuf>,
}

#[derive(Subcommand)]
enum Action {
    /// Prepare the selected runtime and model.
    Install,
    /// Speak a phrase or read stdin.
    #[command(alias = "tts")]
    Say { text: Option<String> },
    /// Open the interactive voice picker.
    Tui,
    /// List Kokoro voices without downloading anything.
    Voices,
    /// Pass arguments directly to audiocpp_cli (no model injected).
    Raw {
        #[arg(last = true)]
        args: Vec<OsString>,
    },
}

fn deliver(wav: &[u8], output: Option<&Path>) -> Result<()> {
    if let Some(path) = output {
        if path == Path::new("-") {
            io::stdout().lock().write_all(wav)?;
        } else {
            std::fs::write(path, wav)?;
        }
        return Ok(());
    }
    let mut temp = tempfile::Builder::new().suffix(".wav").tempfile()?;
    temp.write_all(wav)?;
    let players: &[(&str, &[&str])] = if cfg!(target_os = "macos") {
        &[("afplay", &[])]
    } else {
        &[
            ("pw-play", &[]),
            ("paplay", &[]),
            ("aplay", &["-q"]),
            ("ffplay", &["-nodisp", "-autoexit", "-loglevel", "error"]),
        ]
    };
    for (player, args) in players {
        if Command::new(player)
            .args(*args)
            .arg(temp.path())
            .stdin(std::process::Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
        {
            return Ok(());
        }
    }
    Err("playback failed, try -o speech.wav".into())
}

fn run() -> Result<ExitCode> {
    let Cli {
        command,
        root,
        cli_path,
        model_path,
        model,
        family,
        backend,
        threads,
        voice,
        language,
        speed,
        output,
    } = Cli::parse();
    let config = Config {
        root,
        cli_path,
        model_path,
        model,
        family,
        backend,
        threads,
        voice,
        language,
        speed,
    };
    let action = command.unwrap_or_else(|| {
        if io::stdin().is_terminal() {
            Action::Tui
        } else {
            Action::Say { text: None }
        }
    });
    match action {
        Action::Voices => {
            println!("English presets");
            for &(name, blend) in f_audio::PRESETS {
                let note = if name == "australian" {
                    " + experimental vowel rules"
                } else {
                    ""
                };
                println!("  {name:12} {blend}{note}");
            }
            print!("\nKokoro voices\n{}", include_str!("voices.txt"));
        }
        Action::Raw { args } => {
            let status = Command::new(f_audio::install_cli(&config)?)
                .args(args)
                .status()?;
            return Ok(ExitCode::from(status.code().unwrap_or(1) as u8));
        }
        Action::Install => {
            eprintln!("Preparing audio.cpp and model…");
            let (cli, model) = f_audio::install(&config)?;
            println!("CLI  {}\nModel  {}", cli.display(), model.display());
        }
        Action::Say { text } => {
            let text = match text {
                Some(t) if t != "-" => t,
                _ => io::read_to_string(io::stdin())?,
            };
            if text.trim().is_empty() {
                return Err("empty input".into());
            }
            let wav = Client::new(config)?.synthesize(text.trim())?;
            deliver(&wav, output.as_deref())?;
        }
        Action::Tui => tui::run(config, output.as_deref())?,
    }
    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    run().unwrap_or_else(|e| {
        eprintln!("f-audio: {e}");
        ExitCode::FAILURE
    })
}
