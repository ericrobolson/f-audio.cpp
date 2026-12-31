use f_audio::{Config, blocking::Client};

fn main() -> f_audio::Result<()> {
    let client = Client::new(Config::default())?;
    std::fs::write("speech.wav", client.synthesize("Hello from audio.cpp.")?)?;
    Ok(())
}
