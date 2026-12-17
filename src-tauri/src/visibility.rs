use serde_json::{json, Value};
use std::{io, mem::size_of, sync::Mutex, time::Duration};
use tauri::{Emitter, Manager};
use windows::{
    core::PWSTR,
    Media::{
        Control::{
            GlobalSystemMediaTransportControlsSessionManager as Sessions,
            GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
        },
        MediaPlaybackType,
    },
    Win32::{
        Foundation::{CloseHandle, HWND, RECT},
        Graphics::Gdi::*,
        System::{
            Threading::*,
            WinRT::{RoInitialize, RO_INIT_MULTITHREADED},
        },
        UI::WindowsAndMessaging::*,
    },
};
use winreg::{enums::*, RegKey};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const PREFS: &str = r"Software\IndexIslandPublic";
const NAME: &str = "IndexIslandPublic";
fn startup_command() -> io::Result<String> {
    Ok(format!(
        "\"{}\" --startup",
        std::env::current_exe()?.display()
    ))
}
fn startup(set: Option<bool>) -> io::Result<bool> {
    let root = RegKey::predef(HKEY_CURRENT_USER);
    let key = root.open_subkey_with_flags(
        RUN,
        if set.is_some() {
            KEY_READ | KEY_SET_VALUE
        } else {
            KEY_READ
        },
    )?;
    let expected = startup_command()?;
    let entry = match key.get_value::<String, _>(NAME) {
        Ok(v) => Some(v),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(e),
    };
    if let Some(enabled) = set {
        if entry
            .as_ref()
            .is_some_and(|v| !v.eq_ignore_ascii_case(&expected))
        {
            return Err(io::Error::other(
                "Запись автозагрузки занята другой копией Index",
            ));
        }
        if enabled {
            key.set_value(NAME, &expected)?
        } else if entry.is_some() {
            key.delete_value(NAME)?
        }
        return startup(None);
    }
    Ok(entry.is_some_and(|v| v.eq_ignore_ascii_case(&expected)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reason {
    Game,
    Video,
}
#[derive(Default)]
struct State {
    games: bool,
    video: bool,
    manual: bool,
    override_show: bool,
    visible: bool,
    clear_ticks: u8,
}
impl State {
    fn desired(&mut self, reason: Option<Reason>) -> bool {
        if self.manual {
            return false;
        }
        let hide = match reason {
            Some(Reason::Game) => self.games,
            Some(Reason::Video) => self.video,
            None => false,
        };
        if hide {
            self.clear_ticks = 0;
            return self.override_show;
        }
        self.clear_ticks = self.clear_ticks.saturating_add(1);
        if self.clear_ticks >= 3 {
            self.override_show = false
        }
        self.visible || self.clear_ticks >= 2 || (!self.video && !self.games)
    }
}
pub struct Visibility(Mutex<State>);
impl Default for Visibility {
    fn default() -> Self {
        let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey(PREFS).ok();
        let flag = |name: &str| {
            key.as_ref()
                .and_then(|k| k.get_value::<u32, _>(name).ok())
                .unwrap_or(1)
                != 0
        };
        Self(Mutex::new(State {
            games: flag("games"),
            video: flag("video"),
            visible: true,
            ..Default::default()
        }))
    }
}
#[tauri::command]
pub fn behavior(
    state: tauri::State<Visibility>,
    name: String,
    enabled: bool,
) -> Result<Value, String> {
    let mut s = state.0.lock().unwrap();
    if matches!(name.as_str(), "games" | "video") {
        let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
            .create_subkey(PREFS)
            .map_err(|e| e.to_string())?;
        key.set_value(&name, &(enabled as u32))
            .map_err(|e| e.to_string())?;
        if name == "games" {
            s.games = enabled
        } else {
            s.video = enabled
        }
    }
    let auto = startup((name == "startup").then_some(enabled)).map_err(|e| e.to_string())?;
    Ok(json!({"startup":auto,"games":s.games,"video":s.video}))
}
fn apply(app: &tauri::AppHandle, visible: bool) {
    if let Some(w) = app.get_webview_window("main") {
        if visible {
            if let Ok(h) = w.hwnd() {
                unsafe {
                    let _ = ShowWindow(HWND(h.0), SW_SHOWNOACTIVATE);
                }
            }
        } else {
            let _ = w.emit("island-hidden", ());
            let _ = w.hide();
        }
    }
}
pub fn manual(app: &tauri::AppHandle, visible: bool) {
    let state = app.state::<Visibility>();
    let mut s = state.0.lock().unwrap();
    s.manual = !visible;
    s.override_show = visible;
    s.clear_ticks = 0;
    s.visible = visible;
    drop(s);
    apply(app, visible);
}
pub(crate) fn process(pid: u32) -> String {
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return String::new();
        };
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(handle);
        if ok.is_err() {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..len as usize])
            .rsplit('\\')
            .next()
            .unwrap_or("")
            .trim_end_matches(".exe")
            .to_ascii_lowercase()
    }
}
fn covers(rect: RECT, screen: RECT) -> bool {
    rect.left <= screen.left + 2
        && rect.top <= screen.top + 2
        && rect.right >= screen.right - 2
        && rect.bottom >= screen.bottom - 2
}
fn browser(exe: &str) -> bool {
    matches!(
        exe,
        "chrome"
            | "msedge"
            | "firefox"
            | "brave"
            | "opera"
            | "vivaldi"
            | "browser"
            | "waterfox"
            | "zen"
            | "arc"
            | "chromium"
            | "librewolf"
    )
}
fn player(exe: &str) -> bool {
    matches!(
        exe,
        "vlc"
            | "mpv"
            | "mpvnet"
            | "mpc-hc64"
            | "mpc-hc"
            | "mpc-be64"
            | "mpc-be"
            | "potplayermini64"
            | "potplayermini"
            | "microsoft.media.player"
            | "videoui"
            | "wmplayer"
            | "smplayer"
            | "kodi"
            | "plex"
            | "netflix"
    )
}
fn video_playing(manager: &Sessions, exe: &str, hwnd: HWND) -> bool {
    let Ok(list) = manager.GetSessions() else {
        return false;
    };
    for i in 0..list.Size().unwrap_or(0) {
        let Ok(session) = list.GetAt(i) else { continue };
        let Ok(id) = session.SourceAppUserModelId() else {
            continue;
        };
        let id = id.to_string().to_ascii_lowercase();
        if !id.contains(exe)
            && !(exe == "msedge" && id.contains("microsoftedge"))
            && !(exe == "applicationframehost" && id.contains("zunevideo"))
        {
            continue;
        }
        let Ok(info) = session.GetPlaybackInfo() else {
            continue;
        };
        if info.PlaybackStatus().ok() != Some(Status::Playing) {
            continue;
        }
        if info.PlaybackType().and_then(|t| t.Value()).ok() == Some(MediaPlaybackType::Video) {
            return true;
        }
        if browser(exe) {
            // Some browsers report all sessions as Music. Match the current tab locally.
            let mut buf = [0u16; 512];
            let n = unsafe { GetWindowTextW(hwnd, &mut buf) };
            let tab = String::from_utf16_lossy(&buf[..n as usize]).to_lowercase();
            if tab.contains("youtube music") || tab.contains("spotify") {
                continue;
            }
            let Ok(meta) = session.TryGetMediaPropertiesAsync().and_then(|op| op.get()) else {
                continue;
            };
            let title = meta.Title().unwrap_or_default().to_string().to_lowercase();
            if title.len() >= 3
                && tab.contains(&title)
                && (tab.contains("youtube")
                    || tab.contains("twitch")
                    || tab.contains("rutube")
                    || tab.contains("видео")
                    || tab.contains("vimeo")
                    || tab.contains("netflix"))
            {
                return true;
            }
        }
    }
    false
}
fn detect(island: HWND, manager: Option<&Sessions>, videos: bool) -> Option<Reason> {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() || hwnd == island || IsIconic(hwnd).as_bool() {
            return None;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == std::process::id() {
            return None;
        }
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        if monitor != MonitorFromWindow(island, MONITOR_DEFAULTTONEAREST) {
            return None;
        }
        let mut mi = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let mut rect = RECT::default();
        if !GetMonitorInfoW(monitor, &mut mi).as_bool() || GetWindowRect(hwnd, &mut rect).is_err() {
            return None;
        }
        let mut buf = [0u16; 96];
        let n = GetClassNameW(hwnd, &mut buf);
        let class = String::from_utf16_lossy(&buf[..n as usize]);
        if matches!(
            class.as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
        ) {
            return None;
        }
        let exe = process(pid);
        if matches!(
            exe.as_str(),
            "explorer"
                | "shellexperiencehost"
                | "startmenuexperiencehost"
                | "spotify"
                | "searchhost"
                | "lockapp"
                | "textinputhost"
        ) {
            return None;
        }
        if covers(rect, mi.rcMonitor) {
            if browser(&exe) || player(&exe) || exe == "applicationframehost" {
                return Some(Reason::Video);
            }
            if GetWindowLongW(hwnd, GWL_STYLE) as u32 & WS_CAPTION.0 != WS_CAPTION.0 {
                return Some(Reason::Game);
            }
        }
        if videos && !exe.is_empty() && manager.is_some_and(|m| video_playing(m, &exe, hwnd)) {
            return Some(Reason::Video);
        }
        None
    }
}
pub fn start(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
        let Some(w) = app.get_webview_window("main") else {
            return;
        };
        let Ok(hwnd) = w.hwnd() else { return };
        let state = app.state::<Visibility>();
        let mut manager = None;
        loop {
            let (watch, videos) = {
                let s = state.0.lock().unwrap();
                (!s.manual && (s.games || s.video), s.video)
            };
            if watch && videos && manager.is_none() {
                manager = Sessions::RequestAsync().and_then(|op| op.get()).ok()
            }
            let reason = if watch {
                detect(HWND(hwnd.0), manager.as_ref(), videos)
            } else {
                None
            };
            let mut s = state.0.lock().unwrap();
            let show = s.desired(reason);
            if show != s.visible {
                s.visible = show;
                drop(s);
                apply(&app, show)
            } else {
                drop(s)
            }
            std::thread::sleep(Duration::from_millis(450))
        }
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rules() {
        let mut s = State {
            games: true,
            video: true,
            visible: true,
            ..Default::default()
        };
        assert!(!s.desired(Some(Reason::Game)));
        s.visible = false;
        assert!(!s.desired(None));
        assert!(s.desired(None));
        s.visible = true;
        s.games = false;
        assert!(s.desired(Some(Reason::Game)));
        assert!(!s.desired(Some(Reason::Video)));
        s.override_show = true;
        assert!(s.desired(Some(Reason::Video)));
        s.manual = true;
        assert!(!s.desired(None));
    }
    #[test]
    fn bounds() {
        let r = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        assert!(covers(r, r));
        assert!(!covers(RECT { bottom: 1040, ..r }, r));
    }
}
