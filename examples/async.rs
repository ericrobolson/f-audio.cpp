use f_audio::{Client, Config};

#[tokio::main(flavor = "current_thread")]
async fn main() -> f_audio::Result<()> {
    let client = Client::new(Config::default()).await?;
    std::fs::write(
        "speech.wav",
        client.synthesize("Hello from audio.cpp.").await?,
    )?;
    Ok(())
}
