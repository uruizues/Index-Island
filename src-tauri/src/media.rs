use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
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
fn spotify() -> windows::core::Result<Option<Session>> {
    let list = Manager::RequestAsync()?.get()?.GetSessions()?;
    let mut paused = None;
    for i in 0..list.Size()? {
        let s = list.GetAt(i)?;
        if s.SourceAppUserModelId()?
            .to_string()
            .to_lowercase()
            .contains("spotify")
        {
            if s.GetPlaybackInfo()?.PlaybackStatus()? == Status::Playing {
                return Ok(Some(s));
            }
            paused = Some(s)
        }
    }
    Ok(paused)
}
fn read(action: &str, position: f64, known: &str) -> windows::core::Result<Value> {
    let Some(s) = spotify()? else {
        return Ok(Value::Null);
    };
    let op = match action {
        "toggle" => Some(s.TryTogglePlayPauseAsync()?),
        "next" => Some(s.TrySkipNextAsync()?),
        "prev" => Some(s.TrySkipPreviousAsync()?),
        "seek" => Some(s.TryChangePlaybackPositionAsync((position.max(0.) * 1e7) as i64)?),
        _ => None,
    };
    if let Some(op) = op {
        return Ok(json!(op.get()?));
    }
    let props = s.TryGetMediaPropertiesAsync()?.get()?;
    let title = props.Title()?.to_string();
    let artist = props.Artist()?.to_string();
    let album = props.AlbumTitle()?.to_string();
    let key = format!("{artist}\n{title}\n{album}");
    let playing = s.GetPlaybackInfo()?.PlaybackStatus()? == Status::Playing;
    let timeline = s.GetTimelineProperties()?;
    let duration = timeline.EndTime()?.Duration as f64 / 1e7;
    let stamp = timeline.LastUpdatedTime()?.UniversalTime as f64 / 1e7 - 11644473600.;
    let delta = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
        - stamp;
    let mut pos = timeline.Position()?.Duration as f64 / 1e7;
    if playing && delta > 0. && delta < duration {
        pos += delta
    }
    Ok(
        json!({"key":key,"title":title,"artist":artist,"album":album,"playing":playing,"duration":duration,"time":pos.max(0.).min(duration.max(0.)),"cover":if key!=known{cover(&props)}else{None}}),
    )
}
#[tauri::command]
pub async fn media(action: String, position: f64, known: String) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let init = unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_ok();
        let out = read(&action, position, &known).map_err(|e| e.to_string());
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
    title: String,
    artist: String,
    album: String,
    duration: u64,
) -> Result<String, String> {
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
