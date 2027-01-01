# f-audio

Local text-to-speech in Rust, backed by [audio.cpp](https://github.com/0xShug0/audio.cpp).
Type a phrase in the terminal, pipe in text, or use the blocking and Tokio clients.
The CLI and both clients share one installer and model cache.

## First example · Voice Studio

Run [Voice Studio](examples/voice_studio.rs) from this checkout after installing
the prerequisites below. It opens [the local mixer](http://127.0.0.1:8765)
in your browser. Use Ctrl+C in the terminal to stop the server.

```sh
cargo run --example voice_studio
```

Pick a starting preset, select up to four voices and adjust their shares.
The first voice sets pronunciation. Keep an English voice first for English
text. British voices also offer experimental Australian vowel changes.
Adjust speed, enter a short passage and choose **Generate & play**. The
waveform is seekable and **Save WAV** downloads the current preview.

**Copy preset** puts a single value on the clipboard. For instance,
`bf_lily(80)+hf_alpha(20)~au@1.05` includes Australian vowel rules and 1.05× speed.
Use it as `Config.voice`, pass it to the CLI, or export it for your shell.

```sh
f-audio say "Good morning" --voice 'bf_lily(80)+hf_alpha(20)~au@1.05'
```

To change the crate-wide Kokoro default, replace the string assigned to
`DEFAULT_VOICE` in [src/lib.rs](src/lib.rs) with the copied value, then run
`make install` and rebuild any Rust consumers. Explicit voices replace the
entire default. An explicit speed always overrides a preset's speed.
Copying alone does not edit your source files.

## Quick start

Use Rust 1.89+, curl, tar and the eSpeak NG runtime with its language data.
On Ubuntu, install the runtime and a player with
`sudo apt install curl tar libespeak-ng1 espeak-ng-data alsa-utils`.
On macOS use `brew install espeak-ng`. The dynamic library must be visible to audio.cpp.

```sh
make install                    # release executable in ~/bin
export PATH="$HOME/bin:$PATH"
f-audio install                 # optional, also runs on first synthesis
f-audio                         # interactive terminal
f-audio say "Good morning"
echo "Ready to go" | f-audio -o ready.wav
f-audio say "Hello" -o - > hello.wav
f-audio voices
```

In the TUI, type or paste text. Left and Right cycle voices, Up and Down
adjust speed, and Enter renders. The phrase stays available for comparison.
Ctrl+U clears it and Esc quits. Use `f-audio tui -o preview.wav` to overwrite
the same WAV on each render. Without `-o`, playback uses afplay on macOS or
pw-play, paplay, aplay or ffplay on Linux. Rendering to a file needs no player.

## Voices and pronunciation

The default is **Kokoro-82M Q8** with `af_river(15)+hf_alpha(85)@1.55`.
It uses American English pronunciation, 15% River and 85% Hindi Alpha
style weights, and 1.55× speed. Use `--speed 1` for normal speed with the
same blend. The previous default remains available as `--voice alpha`.
For Hindi, use a Hindi voice directly.

```sh
f-audio say "The next train to Mumbai leaves at nine thirty."
f-audio say "The next train to Mumbai leaves at nine thirty." -v 'bf_emma(1)+hf_beta(3)'
f-audio say 'नमस्ते, आज आपका दिन कैसा है?' --voice hf_alpha
f-audio say "A little slower" --voice af_heart --speed 0.9
export F_AUDIO_VOICE=af_heart   # change the default for this shell
```

The local comparison WAVs in `samples/` are Git-ignored.
In God View, open the files under `samples/` and press Space to play or pause.

### English presets

Use `f-audio say "Good morning" -v american`, set `F_AUDIO_VOICE`, or cycle
through the presets with the TUI arrow keys. The original `alpha` and `beta`
blends and the four variants below read the same sentence in English.
The blend weights describe speaker style. Accent strength varies by phrase.

| Preset | Voice mix |
| --- | --- |
| `american` | 60% American Heart, 40% Hindi Alpha |
| `british` | 60% British Isabella, 40% Hindi Beta |
| `australian` | 80% British Lily, 20% Hindi Alpha with experimental vowel changes |
| `chinese` | 40% American Bella, 60% Mandarin Xiaobei |

Kokoro has no native Australian voice. The `australian` preset approximates
the vowels in *train* and *nine* using audio.cpp phoneme rules inspired by
[Australian English vowel descriptions](https://www.mq.edu.au/faculty-of-medicine-health-and-human-sciences/departments-and-schools/school-of-linguistics-and-human-communication/our-research/phonetics-and-phonology/speech/australian-english-pronunciation-and-transcription/chapter-2-vowels).
Use the preset name to include these rules. Passing the raw blend alone skips them.

Let Kokoro infer the language or set `--language` to match the first voice.
See the [voice and language guide](https://github.com/0xShug0/audio.cpp/blob/v0.9.10-preview/docs/models/kokoro_tts.md)
for blend syntax and language-specific dependencies.

## Shared assets and overrides

The installer selects a pinned [audio.cpp release](https://github.com/0xShug0/audio.cpp/releases/tag/v0.9.10-preview)
for Linux or macOS on x86-64 or ARM64. The default backend is CPU.
First use downloads the runtime and one [GGUF](https://huggingface.co/audio-cpp/audio.cpp-gguf/tree/0dc9c9307387635eb7731ae879671026c6994824/Kokoro-82M-GGUF).
The installer locks updates and checks SHA-256 before publishing each download.
Existing files are trusted and reused offline. To repair a damaged installation,
remove the affected platform directory or GGUF and repeat `f-audio install`.

Set `F_MODELS_DIR` to change the shared model directory. An explicit
`--root`, `F_AUDIO_ROOT`, or Rust `Config.root` takes precedence.

```text
~/local-models/
  audio.cpp/v0.9.10-preview/<platform>/audiocpp_cli
  tts/kokoro-82m/kokoro-82m-q8_0.gguf
```

| Managed model | Download |
| --- | ---: |
| kokoro-q8 (default) | 190 MB |
| kokoro-bf16 | 212 MB |
| kokoro-multilingual (additional language resources) | 933 MB |

```sh
f-audio install --model kokoro-bf16 --root /path/to/cache
f-audio say "Local file" --model-path ./kokoro.gguf --threads 4
f-audio say "Custom build" --cli-path /opt/audio/audiocpp_cli --backend cuda
f-audio raw -- --help
f-audio raw -- --list-devices --json
```

Use `--family` with `--model-path` for another compatible TTS family.
A local model takes precedence over a managed name. Supply both local paths
to bypass installation. For acceleration, select a backend supported by
your binary. Managed Linux builds are CPU-only. `raw` prepares only the CLI,
passes everything after `--` unchanged, and leaves native model selection to you.
Run `f-audio --help` for all `F_AUDIO_*` environment variables. Flags take precedence.

Each request launches a process and buffers one WAV in memory. Use short
passages. Text is passed as a process argument and can be visible to local
process monitors. For long documents see the native `--batch-text-file` options.

## With f-whisper

Install [f-whisper](https://github.com/ericrobolson/f-whisper) and put both
executables on PATH. They share the parent directory and use separate models.
The [shell example](examples/f-whisper.sh) passes the transcript through stdin.

```sh
f-whisper transcribe recording.wav | f-audio say -o readback.wav
examples/f-whisper.sh recording.wav --voice bf_emma
```

## Use from Rust

```toml
[dependencies]
f-audio = { git = "https://github.com/ericrobolson/f-audio.cpp", branch = "main", default-features = false, features = ["sync"] }
```

```rust
use f_audio::{Config, blocking::Client};

fn main() -> f_audio::Result<()> {
    let client = Client::new(Config::default())?;
    let wav = client.synthesize("Hello from Rust.")?;
    std::fs::write("speech.wav", wav)?;
    Ok(())
}
```

For Tokio, enable `async`, import `f_audio::Client` and await both calls.
Enable both features to use both clients. Set overrides through `Config`;
the CLI reads environment variables. See [blocking](examples/blocking.rs)
and [async](examples/async.rs). Each example writes `speech.wav`.

```sh
cargo run --example blocking
cargo run --features async --example async
make test-once
```
