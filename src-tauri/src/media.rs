use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use windows::{
    Media::Control::{
        GlobalSystemMediaTransportControlsSession as Session,
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    },
    Storage::Streams::DataReader,
    Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
};

fn cover(
    s: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionMediaProperties,
) -> Option<String> {
    let stream = s.Thumbnail().ok()?.OpenReadAsync().ok()?.get().ok()?;
    let n = stream.Size().ok()?;
    if n == 0 || n > 6_000_000 {
        return None;
    }
    let rd = DataReader::CreateDataReader(&stream.GetInputStreamAt(0).ok()?).ok()?;
    let len = rd.LoadAsync(n as u32).ok()?.get().ok()?;
    let mut buf = vec![0; len as usize];
    rd.ReadBytes(&mut buf).ok()?;
    let typ = if buf.starts_with(b"\x89PNG") {
        "png"
    } else if buf.starts_with(b"RIFF") {
        "webp"
    } else {
        "jpeg"
    };
    Some(format!(
        "data:image/{};base64,{}",
        typ,
        STANDARD.encode(buf)
    ))
}
fn is_spotify(source: &str) -> bool {
    let source = source.to_ascii_lowercase();
    source == "spotify.exe"
        || source == "spotify"
        || source == "spotifyab.spotifymusic_zpdnekdrzrea0!spotify"
}

struct Entry {
    id: String,
    session: Session,
    playing: bool,
    system_current: bool,
}

fn entries(manager: &Manager) -> windows::core::Result<Vec<Entry>> {
    let current = manager.GetCurrentSession().ok();
    let list = manager.GetSessions()?;
    let mut entries = Vec::new();
    for index in 0..list.Size()? {
        // A player can exit while Windows enumerates sessions. Don't drop every other source.
        let Ok(session) = list.GetAt(index) else { continue };
        let Ok(id) = session.SourceAppUserModelId() else { continue };
        let id = id.to_string();
        if id.is_empty() {
            continue;
        }
        let playing = session
            .GetPlaybackInfo()
            .and_then(|info| info.PlaybackStatus())
            .is_ok_and(|status| status == Status::Playing);
        entries.push(Entry {
            id,
            playing,
            system_current: current.as_ref() == Some(&session),
            session,
        });
    }
    Ok(entries)
}

fn select<'a>(entries: &'a [Entry], source: &str, previous: &str) -> Option<&'a Entry> {
    entries
        .iter()
        .filter(|entry| source.is_empty() || entry.id == source)
        // Prefer live media, then the Windows-selected session, then the existing
        // display to avoid swapping between equally ranked apps every poll.
        .max_by_key(|entry| (entry.playing, entry.system_current, entry.id == previous))
}

fn snapshot(entry: &Entry, known: &str) -> windows::core::Result<Value> {
    let s = &entry.session;
    let props = s.TryGetMediaPropertiesAsync()?.get()?;
    let title = props.Title()?.to_string();
    let artist = props.Artist()?.to_string();
    let album = props.AlbumTitle()?.to_string();
    if title.is_empty() {
        return Ok(Value::Null);
    }
    let key = format!("{}\n{artist}\n{title}\n{album}", entry.id);
    // Browser/video/live players may not publish timeline properties or controls.
    let mut duration = 0.0f64;
    let mut pos = 0.0f64;
    if let Ok(timeline) = s.GetTimelineProperties() {
        let start = timeline.StartTime().map_or(0.0, |time| time.Duration as f64 / 1e7);
        duration = timeline
            .EndTime()
            .map_or(0.0, |time| (time.Duration as f64 / 1e7 - start).max(0.));
        pos = timeline.Position().map_or(0.0, |time| time.Duration as f64 / 1e7 - start);
        if entry.playing && duration > 0. {
            if let Ok(updated) = timeline.LastUpdatedTime() {
                let stamp = updated.UniversalTime as f64 / 1e7 - 11644473600.;
                let delta = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs_f64()
                    - stamp;
                if delta > 0. && delta < duration {
                    pos += delta;
                }
            }
        }
        if duration > 0. {
            pos = pos.min(duration);
        }
    }
    let controls = s.GetPlaybackInfo().and_then(|info| info.Controls()).ok();
    let supports = |test: fn(&windows::Media::Control::GlobalSystemMediaTransportControlsSessionPlaybackControls) -> windows::core::Result<bool>| {
        controls.as_ref().is_some_and(|controls| test(controls).unwrap_or(false))
    };
    Ok(json!({
        "key": key, "title": title, "artist": artist, "album": album,
        "source": entry.id, "spotify": is_spotify(&entry.id),
        "playing": entry.playing, "duration": duration, "time": pos.max(0.),
        "cover": if key != known { cover(&props) } else { None },
        "controls": {
            "toggle": supports(|c| c.IsPlayPauseToggleEnabled())
                || if entry.playing { supports(|c| c.IsPauseEnabled()) } else { supports(|c| c.IsPlayEnabled()) },
            "next": supports(|c| c.IsNextEnabled()),
            "prev": supports(|c| c.IsPreviousEnabled()),
            "seek": supports(|c| c.IsPlaybackPositionEnabled()),
        },
    }))
}

fn read(action: &str, position: f64, known: &str, source: &str, previous: &str) -> windows::core::Result<Value> {
    let manager = Manager::RequestAsync()?.get()?;
    let entries = entries(&manager)?;
    let selected = select(&entries, source, previous);
    if action == "read" {
        let mut sources = BTreeMap::new();
        for entry in &entries {
            let playing = sources.entry(&entry.id).or_insert(false);
            *playing |= entry.playing;
        }
        let sources: Vec<Value> = sources.into_iter()
            .map(|(id, playing)| json!({"id": id, "playing": playing}))
            .collect();
        let current = selected.and_then(|entry| snapshot(entry, known).ok());
        return Ok(json!({"sources": sources, "current": current}));
    }
    // Never redirect a command to a different app if the displayed one went away.
    let Some(entry) = selected.filter(|_| !source.is_empty()) else {
        return Ok(json!(false));
    };
    let s = &entry.session;
    let op = match action {
        "toggle" => {
            let playback = s.GetPlaybackInfo()?.Controls()?;
            if playback.IsPlayPauseToggleEnabled()? {
                s.TryTogglePlayPauseAsync()?
            } else if entry.playing {
                s.TryPauseAsync()?
            } else {
                s.TryPlayAsync()?
            }
        },
        "next" => s.TrySkipNextAsync()?,
        "prev" => s.TrySkipPreviousAsync()?,
        "seek" => {
            let start = s.GetTimelineProperties()?.StartTime()?.Duration;
            s.TryChangePlaybackPositionAsync(start.saturating_add((position.max(0.) * 1e7) as i64))?
        },
        _ => return Ok(json!(false)),
    };
    Ok(json!(op.get()?))
}

#[tauri::command]
pub async fn media(action: String, position: f64, known: String, source: String, previous: String) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let init = unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_ok();
        let out = read(&action, position, &known, &source, &previous).map_err(|e| e.to_string());
        if init {
            unsafe { RoUninitialize() }
        }
        out
    })
    .await
    .map_err(|e| e.to_string())?
}
fn fetch(title: &str, artist: &str, album: &str, duration: u64) -> Result<String, String> {
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(9)))
        .build();
    let agent: ureq::Agent = config.into();
    let mut req = agent
        .get("https://lrclib.net/api/get")
        .header("User-Agent", "Index/0.2 (Windows desktop music widget)")
        .query("track_name", title)
        .query("artist_name", artist);
    if !album.is_empty() {
        req = req.query("album_name", album)
    }
    if duration > 0 {
        req = req.query("duration", duration.to_string())
    }
    let body = req
        .call()
        .map_err(|e| e.to_string())?
        .body_mut()
        .read_to_string()
        .map_err(|e| e.to_string())?;
    let obj: Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    Ok(obj["syncedLyrics"].as_str().unwrap_or("").into())
}
#[tauri::command]
pub async fn synced(
    source: String,
    title: String,
    artist: String,
    album: String,
    duration: u64,
) -> Result<String, String> {
    if !is_spotify(&source) {
        return Ok(String::new());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let result = fetch(&title, &artist, &album, duration);
        if !album.is_empty() && result.as_ref().is_err_and(|e| e.contains("404")) {
            fetch(&title, &artist, "", duration)
        } else {
            result
        }
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn forecast(lat: f64, lon: f64) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || weather(lat, lon))
        .await
        .map_err(|e| e.to_string())?
}
fn weather(lat: f64, lon: f64) -> Result<Value, String> {
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .build();
    let agent: ureq::Agent = config.into();
    let body=agent.get("https://api.open-meteo.com/v1/forecast?current=temperature_2m,weather_code,apparent_temperature,wind_speed_10m,relative_humidity_2m,visibility,is_day&hourly=temperature_2m,weather_code,is_day&daily=weather_code,temperature_2m_max,temperature_2m_min&timezone=auto&wind_speed_unit=ms&forecast_days=4").query("latitude",lat.to_string()).query("longitude",lon.to_string()).call().map_err(|e|e.to_string())?.body_mut().read_to_string().map_err(|e|e.to_string())?;
    serde_json::from_str(&body).map_err(|e| e.to_string())
}
#[tauri::command]
pub async fn cities(query: String) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || geocode(query.trim()))
        .await
        .map_err(|e| e.to_string())?
}
fn geocode(query: &str) -> Result<Value, String> {
    if !(2..=90).contains(&query.chars().count()) {
        return Err("Укажите название города".into());
    }
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(8)))
        .build();
    let agent: ureq::Agent = config.into();
    let body = agent
        .get("https://geocoding-api.open-meteo.com/v1/search")
        .query("name", query)
        .query("language", "ru")
        .query("count", "6")
        .call()
        .map_err(|e| e.to_string())?
        .body_mut()
        .read_to_string()
        .map_err(|e| e.to_string())?;
    let data: Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    Ok(data["results"].clone())
}
