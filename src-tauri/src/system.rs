use brightness::blocking::{brightness_devices, Brightness};
use serde_json::{json, Value};
use std::ffi::c_void;
use windows::{
    core::{IUnknown_Vtbl, Interface, Result as WinResult, GUID, HRESULT, PCWSTR, PWSTR},
    Devices::Radios::{Radio, RadioAccessStatus, RadioKind, RadioState},
    Win32::{
        Devices::FunctionDiscovery::PKEY_Device_FriendlyName,
        Media::Audio::{Endpoints::IAudioEndpointVolume, *},
        System::{
            Com::*,
            WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
        },
    },
};

// Windows desktop COM interfaces. Keep the ABI-specific calls isolated here.
windows_core::imp::define_interface!(Quiet, QuietTable, 0x6bff4732_81ec_4ffb_ae67_b6c1bc29631f);
#[repr(C)]
pub struct QuietTable {
    base: IUnknown_Vtbl,
    get: unsafe extern "system" fn(*mut c_void, *mut PWSTR) -> HRESULT,
    set: unsafe extern "system" fn(*mut c_void, PCWSTR) -> HRESULT,
}
windows_core::imp::define_interface!(Policy, PolicyTable, 0xf8679f50_850a_41cf_9c72_430f290290c8);
#[repr(C)]
pub struct PolicyTable {
    base: IUnknown_Vtbl,
    // Ten methods from GetMixFormat through SetPropertyValue precede SetDefaultEndpoint.
    unused: [usize; 10],
    set: unsafe extern "system" fn(*mut c_void, PCWSTR, ERole) -> HRESULT,
}
fn take_string(ptr: PWSTR) -> String {
    unsafe {
        if ptr.is_null() {
            return String::new();
        }
        let s = ptr.to_string().unwrap_or_default();
        CoTaskMemFree(Some(ptr.0.cast()));
        s
    }
}
fn profile(set: Option<bool>) -> WinResult<String> {
    unsafe {
        let q: Quiet = CoCreateInstance(
            &GUID::from_u128(0xf53321fa_34f8_4b7f_b9a3_361877cb94cf),
            None,
            CLSCTX_ALL,
        )?;
        if let Some(on) = set {
            let name = if on {
                windows::core::w!("Microsoft.QuietHoursProfile.PriorityOnly")
            } else {
                windows::core::w!("Microsoft.QuietHoursProfile.Unrestricted")
            };
            (q.vtable().set)(q.as_raw(), name).ok()?;
        }
        let mut id = PWSTR::null();
        (q.vtable().get)(q.as_raw(), &mut id).ok()?;
        Ok(take_string(id))
    }
}
fn devices() -> WinResult<IMMDeviceEnumerator> {
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
}
fn endpoint(flow: EDataFlow) -> WinResult<IAudioEndpointVolume> {
    unsafe {
        devices()?
            .GetDefaultAudioEndpoint(flow, eConsole)?
            .Activate(CLSCTX_ALL, None)
    }
}
fn outputs() -> WinResult<Value> {
    unsafe {
        let dev = devices()?;
        let id = dev
            .GetDefaultAudioEndpoint(eRender, eConsole)
            .and_then(|d| d.GetId())
            .map(take_string)
            .unwrap_or_default();
        let list = dev.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        let mut rows = vec![];
        for i in 0..list.GetCount()? {
            let Ok(d) = list.Item(i) else { continue };
            let Ok(key) = d.GetId().map(take_string) else {
                continue;
            };
            let name = d
                .OpenPropertyStore(STGM_READ)
                .and_then(|p| p.GetValue(&PKEY_Device_FriendlyName))
                .map(|v| v.to_string())
                .unwrap_or_else(|_| format!("Выход {}", i + 1));
            rows.push(json!({"id":key,"name":name,"active":id==key}));
        }
        Ok(json!(rows))
    }
}
fn output(key: &str) -> WinResult<()> {
    if !outputs()?
        .as_array()
        .unwrap()
        .iter()
        .any(|d| d["id"] == key)
    {
        return Err(windows::core::Error::from_hresult(
            windows::Win32::Foundation::E_INVALIDARG,
        ));
    }
    unsafe {
        let policy: Policy = CoCreateInstance(
            &GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9),
            None,
            CLSCTX_ALL,
        )?;
        let wide = windows::core::HSTRING::from(key);
        for role in [eConsole, eMultimedia] {
            (policy.vtable().set)(policy.as_raw(), PCWSTR(wide.as_ptr()), role).ok()?;
        }
        Ok(())
    }
}
fn radios(kind: RadioKind, value: Option<bool>) -> Option<bool> {
    let list = Radio::GetRadiosAsync().ok()?.get().ok()?;
    let mut found = false;
    let mut any = false;
    for i in 0..list.Size().ok()? {
        let radio = list.GetAt(i).ok()?;
        if radio.Kind().ok()? != kind {
            continue;
        }
        if radio.State().ok()? == RadioState::Disabled {
            continue;
        }
        found = true;
        if let Some(on) = value {
            let state = if on { RadioState::On } else { RadioState::Off };
            if radio.State().ok()? != state
                && radio.SetStateAsync(state).ok()?.get().ok()? != RadioAccessStatus::Allowed
            {
                return None;
            }
        }
        any |= radio.State().ok()? == RadioState::On;
    }
    found.then_some(any)
}
fn display(set: Option<u32>) -> Option<u32> {
    for d in brightness_devices().flatten() {
        if let Ok(n) = d.get() {
            if let Some(level) = set {
                d.set(level).ok()?;
                return Some(level);
            }
            return Some(n);
        }
    }
    None
}
fn snapshot() -> Value {
    let out = endpoint(eRender).ok();
    unsafe {
        json!({"outputs":outputs().unwrap_or_else(|_|json!([])),
 "volume":out.as_ref().and_then(|v|v.GetMasterVolumeLevelScalar().ok()).map(|v|(100.*v).round() as u32),
 "mute":out.and_then(|v|v.GetMute().ok()).map(|v|v.as_bool()),
 "mic":endpoint(eCapture).and_then(|v|v.GetMute()).ok().map(|v|v.as_bool()),
 "quiet":profile(None).ok().map(|v|!v.is_empty()&&!v.ends_with("Unrestricted")),
 "wifi":radios(RadioKind::WiFi,None),"bluetooth":radios(RadioKind::Bluetooth,None),"light":display(None)})
    }
}
fn run(action: &str, value: u32, key: &str) -> Result<Value, String> {
    let on = value != 0;
    let level = value.min(100);
    let unavailable = "Windows не разрешила изменение или устройство недоступно";
    unsafe {
        match action {
            "read" => return Ok(snapshot()),
            "wifi" | "bluetooth" => {
                let kind = if action == "wifi" {
                    RadioKind::WiFi
                } else {
                    RadioKind::Bluetooth
                };
                radios(kind, Some(on)).ok_or(unavailable)?;
            }
            "light" => {
                display(Some(level)).ok_or("Яркость недоступна на этом экране")?;
            }
            "quiet" => {
                let id = profile(Some(on)).map_err(|_| unavailable)?;
                if (!id.is_empty() && !id.ends_with("Unrestricted")) != on {
                    return Err(unavailable.into());
                }
            }
            "volume" => {
                let v = endpoint(eRender).map_err(|_| unavailable)?;
                v.SetMasterVolumeLevelScalar(level as f32 / 100., std::ptr::null())
                    .map_err(|_| unavailable)?;
                if level > 0 && v.GetMute().is_ok_and(|m| m.as_bool()) {
                    v.SetMute(false, std::ptr::null())
                        .map_err(|_| unavailable)?
                }
            }
            "mute" | "mic" => endpoint(if action == "mic" { eCapture } else { eRender })
                .and_then(|v| v.SetMute(on, std::ptr::null()))
                .map_err(|_| unavailable)?,
            "output" => output(key).map_err(|_| "Не удалось переключить аудиовыход")?,
            _ => return Err("Неизвестное действие".into()),
        }
    }
    Ok(Value::Null)
}
#[tauri::command]
pub async fn system(action: String, value: u32, key: String) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let init = unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_ok();
        let r = run(&action, value, &key);
        if init {
            unsafe { RoUninitialize() }
        }
        r
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn request_radio(app: tauri::AppHandle) -> bool {
    // Windows requires the access request to start on the UI thread.
    // Wait on a worker so the permission dialogue can process events.
    let (send, recv) = std::sync::mpsc::channel();
    if app
        .run_on_main_thread(move || {
            let _ = send.send(Radio::RequestAccessAsync());
        })
        .is_err()
    {
        return false;
    }
    tauri::async_runtime::spawn_blocking(move || {
        let init = unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_ok();
        let allowed = recv
            .recv_timeout(std::time::Duration::from_secs(8))
            .ok()
            .and_then(Result::ok)
            .and_then(|op| op.get().ok())
            == Some(RadioAccessStatus::Allowed);
        if init {
            unsafe { RoUninitialize() }
        }
        allowed
    })
    .await
    .unwrap_or(false)
}
