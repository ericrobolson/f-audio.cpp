//! cargo run --example voice_studio
use f_audio::{Config, PRESETS, blocking::Client};
use serde_json::{Value, json};
use std::{io::Read, process::Command};
use tiny_http::{Method, Request, Response, Server};

const VOICES: &str = include_str!("../src/voices.txt");

fn render(body: &str) -> Result<Vec<u8>, String> {
    let input: Value = serde_json::from_str(body).map_err(|e| e.to_string())?;
    let text = input["text"].as_str().unwrap_or_default().trim();
    let preset = input["preset"].as_str().unwrap_or_default();
    if text.is_empty() || text.chars().count() > 500 || text.contains('\0') {
        return Err("Enter 1–500 characters.".into());
    }
    let config = Config {
        voice: Some(preset.into()),
        ..Default::default()
    };
    let blend = config.voice_id().unwrap();
    let parts: Vec<_> = blend.split('+').collect();
    if parts.len() > 4 || !(0.5..=2.).contains(&config.effective_speed().unwrap_or(1.)) {
        return Err("Use up to four voices and a speed between 0.5 and 2.".into());
    }
    for part in parts {
        let (id, weight) = part
            .strip_suffix(')')
            .and_then(|p| p.split_once('('))
            .unwrap_or((part, "1"));
        if !VOICES
            .split_whitespace()
            .any(|v| v == id && id.contains('_'))
            || !weight.parse::<u8>().is_ok_and(|n| (1..=100).contains(&n))
        {
            return Err("Invalid Kokoro voice or weight.".into());
        }
    }
    Client::new(config)
        .and_then(|c| c.synthesize(text))
        .map_err(|e| e.to_string())
}

fn serve(mut req: Request, host: &str) -> std::io::Result<()> {
    let header = |key: &'static str| {
        req.headers()
            .iter()
            .find(|h| h.field.equiv(key))
            .map(|h| h.value.as_str())
    };
    let reply = |data: Vec<u8>, mime: &str| {
        Response::from_data(data)
            .with_header(tiny_http::Header::from_bytes("Content-Type", mime).unwrap())
            .with_header(
                "X-Frame-Options: DENY"
                    .parse::<tiny_http::Header>()
                    .unwrap(),
            )
    };
    if header("Host") != Some(host) {
        return req.respond(Response::empty(403));
    }
    let response = match (req.method(), req.url()) {
        (&Method::Get, "/") => reply(
            include_bytes!("studio.html").to_vec(),
            "text/html; charset=utf-8",
        ),
        (&Method::Get, "/voices") => {
            let presets: Vec<_> = PRESETS
                .iter()
                .map(|&(name, blend)| {
                    let config = Config {
                        voice: Some(name.into()),
                        ..Default::default()
                    };
                    json!([name, blend, config.australian()])
                })
                .collect();
            let default = Config::default();
            reply(json!({"voices":VOICES,"presets":presets,"blend":default.voice_id(),"au":default.australian(),"speed":default.effective_speed().unwrap_or(1.)}).to_string().into_bytes(),"application/json")
        }
        (&Method::Post, "/preview")
            if header("Origin") == Some(format!("http://{host}").as_str())
                && header("Content-Type") == Some("application/json") =>
        {
            let mut body = String::new();
            req.as_reader().take(8192).read_to_string(&mut body)?;
            match render(&body) {
                Ok(wav) => reply(wav, "audio/wav"),
                Err(message) => {
                    reply(message.into_bytes(), "text/plain; charset=utf-8").with_status_code(400)
                }
            }
        }
        _ => return req.respond(Response::empty(404)),
    };
    req.respond(response)
}

fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let server = Server::http("127.0.0.1:8765")?;
    let host = server.server_addr().to_string();
    let url = format!("http://{host}");
    println!("Voice Studio  {url}  (Ctrl+C to stop)");
    if !std::env::args().any(|s| s == "--no-open") {
        let open = if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        let _ = Command::new(open).arg(url).spawn();
    }
    for req in server.incoming_requests() {
        if let Err(e) = serve(req, &host) {
            eprintln!("{e}");
        }
    }
    Ok(())
}
