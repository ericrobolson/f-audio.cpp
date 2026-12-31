use super::{Client, Config, Result, deliver};
use crossterm::{
    cursor::{Hide, MoveTo, Show},
    event::{
        self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyCode, KeyEventKind,
        KeyModifiers,
    },
    execute, queue,
    style::{Print, Stylize},
    terminal::{self, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen},
};
use std::{
    io::{self, IsTerminal, Write},
    path::Path,
};

struct Screen;
impl Drop for Screen {
    fn drop(&mut self) {
        let _ = execute!(
            io::stdout(),
            Show,
            DisableBracketedPaste,
            LeaveAlternateScreen
        );
        let _ = terminal::disable_raw_mode();
    }
}

fn draw(config: &Config, text: &str, status: &str, out: Option<&Path>) -> io::Result<()> {
    let mut screen = io::stdout().lock();
    let (w, h) = terminal::size()?;
    let rows = [
        "f-audio   /   Local speech".to_string(),
        format!("Voice    {}", config.preset().unwrap_or("model default")),
        format!("Speed    {:.2}x", config.effective_speed().unwrap_or(1.)),
        format!(
            "Output   {}",
            out.map_or("speakers".into(), |p| p.display().to_string())
        ),
        String::new(),
        format!("> {text}"),
        String::new(),
        status.to_owned(),
        "Enter render   Left/Right voice   Up/Down speed   Ctrl+U clear   Esc quit".into(),
    ];
    queue!(screen, Clear(ClearType::All))?;
    for (i, line) in rows.iter().take(h as usize).enumerate() {
        let width = w.saturating_sub(2) as usize;
        let clean = line.chars().filter(|c| !c.is_control()).collect::<String>();
        let skip = if i == 5 {
            clean.chars().count().saturating_sub(width)
        } else {
            0
        };
        let label = clean.chars().skip(skip).take(width).collect::<String>();
        let style = match i {
            0 => label.bold().cyan(),
            5 => label.bold(),
            7 => label.yellow(),
            _ => label.stylize(),
        };
        queue!(screen, MoveTo(1, i as u16), Print(style))?;
    }
    screen.flush()
}

pub fn run(mut config: Config, out: Option<&Path>) -> Result<()> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() || out == Some(Path::new("-")) {
        return Err("TUI requires a terminal. Use say for pipes or -o -".into());
    }
    let mut voices = vec![config.voice.clone()];
    if config.family == "kokoro_tts" {
        for &(name, blend) in f_audio::PRESETS {
            if Some(name) != config.preset()
                && !(config.voice.is_none()
                    && f_audio::DEFAULT_VOICE == blend
                    && name != "australian")
            {
                voices.push(Some(name.into()));
            }
        }
        for line in include_str!("voices.txt").lines() {
            if let Some((_, ids)) = line.split_once("  ") {
                voices.extend(ids.split_whitespace().map(|v| Some(v.into())));
            }
        }
    }
    let mut index = 0;
    let mut text = String::new();
    let mut status = "Type or paste a phrase".to_owned();
    terminal::enable_raw_mode()?;
    let _guard = Screen;
    execute!(
        io::stdout(),
        EnterAlternateScreen,
        EnableBracketedPaste,
        Hide
    )?;
    loop {
        draw(&config, &text, &status, out)?;
        let key = match event::read()? {
            Event::Paste(s) => {
                text.push_str(&s.replace(['\r', '\n'], " "));
                continue;
            }
            Event::Key(k) if k.kind != KeyEventKind::Release => k,
            _ => continue,
        };
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Esc => break,
            KeyCode::Char('c') if ctrl => break,
            KeyCode::Char('u') if ctrl => text.clear(),
            KeyCode::Char(c) if !ctrl => text.push(c),
            KeyCode::Backspace => {
                text.pop();
            }
            KeyCode::Left | KeyCode::Right => {
                index = (index
                    + if key.code == KeyCode::Right {
                        1
                    } else {
                        voices.len() - 1
                    })
                    % voices.len();
                config.voice = voices[index].clone();
            }
            KeyCode::Up | KeyCode::Down => {
                let delta = if key.code == KeyCode::Up { 0.05 } else { -0.05 };
                config.speed =
                    Some((config.effective_speed().unwrap_or(1.) + delta).clamp(0.25, 4.));
            }
            KeyCode::Enter if !text.trim().is_empty() => {
                draw(&config, &text, "Preparing assets and rendering…", out)?;
                let result = Client::new(config.clone())
                    .and_then(|c| c.synthesize(&text))
                    .map_err(Into::into)
                    .and_then(|wav| deliver(&wav, out));
                status = match result {
                    Ok(()) => "Done. Adjust settings and press Enter to compare.".into(),
                    Err(e) => e.to_string(),
                };
            }
            _ => {}
        }
    }
    Ok(())
}
