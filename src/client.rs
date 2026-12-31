use crate::{Config, Result, engine};
use tokio::task::spawn_blocking;

#[derive(Clone, Debug)]
pub struct Client(engine::Client);
impl Client {
    pub async fn new(config: Config) -> Result<Self> {
        Ok(Self(
            spawn_blocking(move || engine::Client::new(config)).await??,
        ))
    }
    pub async fn synthesize(&self, text: &str) -> Result<Vec<u8>> {
        let client = self.0.clone();
        let text = text.to_owned();
        spawn_blocking(move || client.synthesize(&text)).await?
    }
}
