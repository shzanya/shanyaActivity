use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::apps::{self, Kind};
use crate::detectable::{DetectedApp, Index};
use crate::format;
use crate::i18n::{self, t};
use crate::model::AppIdentity;
use crate::tracker::{Live, SharedLive, lock};

pub const REPOSITORY: &str = "https://github.com/shzanya/Win-Activity-Tracker";
const CLIENT_ID: &str = match option_env!("SHANYA_DISCORD_CLIENT_ID") {
    Some(id) if !id.is_empty() => id,
    _ => "1579913159626457090",
};
const UPDATE_EVERY: Duration = Duration::from_secs(15);
const INDEX_RETRY: Duration = Duration::from_secs(3600);
const POLL: Duration = Duration::from_millis(250);
const OP_HANDSHAKE: u32 = 0;
const OP_FRAME: u32 = 1;
const OP_CLOSE: u32 = 2;
const TEXT_LIMIT: usize = 128;

#[derive(Clone, Debug, PartialEq)]
pub enum PresenceImage {
    Application,
    Url(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Presence {
    pub client_id: String,
    pub title: String,
    pub detected: bool,
    pub details: String,
    pub state: String,
    pub image: PresenceImage,
    pub started: i64,
}

#[derive(Clone, Debug)]
pub struct DiscordStatus {
    pub presence: Presence,
    pub connected: bool,
}

pub fn compose(live: &Live, detected: Option<&DetectedApp>) -> Presence {
    let text = t();
    let app = live.current_app.as_ref();
    let started = app
        .and_then(|a| live.running.iter().find(|r| r.app.exe == a.exe))
        .and_then(|r| r.started)
        .unwrap_or(live.launched)
        .timestamp();

    if let (Some(_), Some(game)) = (app, detected) {
        return Presence {
            client_id: game.id.clone(),
            title: game.name.clone(),
            detected: true,
            details: String::new(),
            state: String::new(),
            image: PresenceImage::Application,
            started,
        };
    }

    let time = format::duration(live.today.screen_seconds / 60 * 60);
    let (details, state, image) = match app {
        Some(app) => (
            activity_line(app),
            i18n::fill(text.state_today, &[("time", &time)]),
            apps::icon_url(&app.exe).map_or(PresenceImage::Application, PresenceImage::Url),
        ),
        None => (
            i18n::fill(text.details_idle, &[("time", &time)]),
            i18n::fill(text.state_count, &[("count", &live.running.len().to_string())]),
            PresenceImage::Application,
        ),
    };
    Presence {
        client_id: CLIENT_ID.to_owned(),
        title: "shanyaActivity".to_owned(),
        detected: false,
        details: clip(&details),
        state: clip(&state),
        image,
        started,
    }
}

fn activity_line(app: &AppIdentity) -> String {
    let text = t();
    let template = match Kind::of(&app.exe) {
        Kind::Browser => text.verb_browser,
        Kind::Music => text.verb_music,
        Kind::Video => text.verb_video,
        Kind::Code => text.verb_code,
        Kind::Design => text.verb_design,
        Kind::Stream => text.verb_stream,
        Kind::Chat => text.verb_chat,
        Kind::Assistant => text.verb_assistant,
        Kind::Work => text.verb_work,
        Kind::Files => text.verb_files,
        Kind::Other => text.verb_other,
    };
    i18n::fill(template, &[("app", &app.name)])
}

fn clip(text: &str) -> String {
    text.chars().take(TEXT_LIMIT).collect()
}

fn activity(presence: &Presence) -> Value {
    let mut activity = json!({
        "type": 0,
        "timestamps": { "start": presence.started },
        "buttons": [{ "label": t().github_button, "url": REPOSITORY }]
    });
    if let PresenceImage::Url(url) = &presence.image {
        activity["assets"] = json!({ "large_image": url, "large_text": presence.details });
    }
    for (key, value) in [("details", &presence.details), ("state", &presence.state)] {
        if value.chars().count() >= 2 {
            activity[key] = json!(value);
        }
    }
    activity
}

pub struct DiscordPresence {
    stop: Arc<AtomicBool>,
}

impl DiscordPresence {
    pub fn spawn(live: SharedLive, cache_path: PathBuf) -> Option<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let stopping = Arc::clone(&stop);
        std::thread::Builder::new().name("discord".into()).spawn(move || run(&live, &cache_path, &stopping)).ok()?;
        Some(Self { stop })
    }
}

impl Drop for DiscordPresence {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn run(live: &SharedLive, cache_path: &std::path::Path, stop: &AtomicBool) {
    let mut index: Option<Index> = None;
    let mut index_tried: Option<Instant> = None;
    let mut connection: Option<(String, Ipc)> = None;
    let mut shown: Option<Value> = None;
    let mut next = Instant::now();

    while !stop.load(Ordering::Relaxed) {
        std::thread::sleep(POLL);
        if Instant::now() < next {
            continue;
        }
        next = Instant::now() + UPDATE_EVERY;

        let enabled = lock(live).settings.discord_presence;
        if !enabled {
            connection = None;
            shown = None;
            lock(live).discord = None;
            continue;
        }
        if index.is_none() && index_tried.is_none_or(|at| at.elapsed() >= INDEX_RETRY) {
            index_tried = Some(Instant::now());
            index = Index::load(cache_path);
        }

        let presence = {
            let live = lock(live);
            let detected = live.current_app.as_ref().and_then(|app| index.as_ref()?.find(&app.path));
            compose(&live, detected)
        };
        if connection.as_ref().is_none_or(|(id, _)| *id != presence.client_id) {
            connection = Ipc::connect(&presence.client_id).ok().map(|ipc| (presence.client_id.clone(), ipc));
            shown = None;
        }
        let payload = activity(&presence);
        if let Some((_, ipc)) = connection.as_mut()
            && shown.as_ref() != Some(&payload)
        {
            match ipc.set_activity(&payload) {
                Ok(()) => shown = Some(payload),
                Err(_) => connection = None,
            }
        }
        lock(live).discord = Some(DiscordStatus { presence, connected: connection.is_some() });
    }
}

struct Ipc {
    pipe: File,
    nonce: u64,
}

impl Ipc {
    fn connect(client_id: &str) -> io::Result<Self> {
        for index in 0..10 {
            let Ok(pipe) = OpenOptions::new().read(true).write(true).open(format!(r"\\.\pipe\discord-ipc-{index}"))
            else {
                continue;
            };
            let mut ipc = Self { pipe, nonce: 0 };
            ipc.send(OP_HANDSHAKE, &json!({ "v": 1, "client_id": client_id }))?;
            if ipc.receive()?.0 == OP_FRAME {
                return Ok(ipc);
            }
        }
        Err(io::ErrorKind::NotFound.into())
    }

    fn set_activity(&mut self, activity: &Value) -> io::Result<()> {
        self.nonce += 1;
        let request = json!({
            "cmd": "SET_ACTIVITY",
            "args": { "pid": std::process::id(), "activity": activity },
            "nonce": self.nonce.to_string()
        });
        self.send(OP_FRAME, &request)?;
        let (op, reply) = self.receive()?;
        if op == OP_CLOSE || reply.get("evt").and_then(Value::as_str) == Some("ERROR") {
            return Err(io::Error::other("discord rejected the activity"));
        }
        Ok(())
    }

    fn send(&mut self, op: u32, payload: &Value) -> io::Result<()> {
        let body = serde_json::to_vec(payload)?;
        let mut frame = Vec::with_capacity(body.len() + 8);
        frame.extend(op.to_le_bytes());
        frame.extend((body.len() as u32).to_le_bytes());
        frame.extend(body);
        self.pipe.write_all(&frame)
    }

    fn receive(&mut self) -> io::Result<(u32, Value)> {
        let mut header = [0u8; 8];
        self.pipe.read_exact(&mut header)?;
        let op = u32::from_le_bytes([header[0], header[1], header[2], header[3]]);
        let len = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
        let mut body = vec![0u8; len];
        self.pipe.read_exact(&mut body)?;
        Ok((op, serde_json::from_slice(&body).unwrap_or(Value::Null)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activity_is_playing_with_github_button() {
        let presence = Presence {
            client_id: CLIENT_ID.into(),
            title: "Dota 2".into(),
            detected: true,
            details: String::new(),
            state: String::new(),
            image: PresenceImage::Application,
            started: 1,
        };
        let payload = activity(&presence);
        assert_eq!(payload["type"], 0);
        assert!(payload.get("details").is_none());
        assert!(payload.get("assets").is_none());
        assert_eq!(payload["buttons"][0]["url"], REPOSITORY);
        assert_eq!(clip(&"x".repeat(300)).len(), TEXT_LIMIT);
    }
}
