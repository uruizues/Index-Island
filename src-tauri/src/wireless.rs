use serde_json::{json, Value};
use windows::{
    core::{HSTRING, PCWSTR},
    Devices::{
        Bluetooth::{BluetoothDevice, BluetoothLEDevice},
        Enumeration::DeviceInformation,
    },
    Foundation::Uri,
    Networking::Connectivity::NetworkInformation,
    System::Launcher,
    Win32::{
        Foundation::HANDLE,
        NetworkManagement::WiFi::*,
        System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
    },
};

struct Client(HANDLE);
impl Drop for Client {
    fn drop(&mut self) {
        unsafe {
            WlanCloseHandle(self.0, None);
        }
    }
}
struct List<T>(*mut T);
impl<T> Drop for List<T> {
    fn drop(&mut self) {
        unsafe {
            if !self.0.is_null() {
                WlanFreeMemory(self.0.cast())
            }
        }
    }
}
fn networks(connect: &str) -> Result<Vec<Value>, u32> {
    let mut rows = Vec::new();
    unsafe {
        let mut handle = HANDLE::default();
        let mut version = 0;
        let err = WlanOpenHandle(2, None, &mut version, &mut handle);
        if err != 0 {
            return Err(err);
        }
        let client = Client(handle);
        let mut adapters = List(std::ptr::null_mut());
        let err = WlanEnumInterfaces(client.0, None, &mut adapters.0);
        if err != 0 || adapters.0.is_null() {
            return Err(err);
        }
        // Both WLAN lists end with a variable-length array allocated by Windows.
        let list = std::slice::from_raw_parts(
            std::ptr::addr_of!((*adapters.0).InterfaceInfo).cast::<WLAN_INTERFACE_INFO>(),
            (*adapters.0).dwNumberOfItems as usize,
        );
        let mut failure = None;
        for a in list {
            let mut items = List(std::ptr::null_mut());
            let err =
                WlanGetAvailableNetworkList(client.0, &a.InterfaceGuid, 0, None, &mut items.0);
            if err != 0 || items.0.is_null() {
                failure = Some(err);
                continue;
            }
            let nets = std::slice::from_raw_parts(
                std::ptr::addr_of!((*items.0).Network).cast::<WLAN_AVAILABLE_NETWORK>(),
                (*items.0).dwNumberOfItems as usize,
            );
            for n in nets {
                let ssid = &n.dot11Ssid;
                let name =
                    String::from_utf8_lossy(&ssid.ucSSID[..(ssid.uSSIDLength as usize).min(32)])
                        .into_owned();
                if name.is_empty() {
                    continue;
                }
                let connected = n.dwFlags & WLAN_AVAILABLE_NETWORK_CONNECTED != 0;
                let saved = n.dwFlags & WLAN_AVAILABLE_NETWORK_HAS_PROFILE != 0;
                let profile = String::from_utf16_lossy(
                    &n.strProfileName
                        [..n.strProfileName.iter().position(|v| *v == 0).unwrap_or(256)],
                );
                let key = if saved && !profile.is_empty() {
                    format!("{:?}/{}", a.InterfaceGuid, profile)
                } else {
                    String::new()
                };
                if !connect.is_empty() && key == connect {
                    let params = WLAN_CONNECTION_PARAMETERS {
                        wlanConnectionMode: wlan_connection_mode_profile,
                        strProfile: PCWSTR(n.strProfileName.as_ptr()),
                        dot11BssType: n.dot11BssType,
                        ..Default::default()
                    };
                    let err = WlanConnect(client.0, &a.InterfaceGuid, &params, None);
                    return if err == 0 { Ok(vec![]) } else { Err(err) };
                }
                rows.push(json!({"name":name,"connected":connected,"quality":n.wlanSignalQuality,"protected":n.bSecurityEnabled.as_bool(),"key":key}));
            }
        }
        if !connect.is_empty() {
            return Err(1168);
        }
        if rows.is_empty() {
            if let Some(err) = failure {
                return Err(err);
            }
        }
    }
    rows.sort_by_key(|r| {
        std::cmp::Reverse((
            r["connected"] == true,
            r["key"] != "",
            r["quality"].as_u64(),
        ))
    });
    let mut seen = std::collections::HashSet::new();
    rows.retain(|row| seen.insert((row["name"].to_string(), row["protected"].as_bool())));
    Ok(rows)
}
fn wifi() -> Value {
    let (mut rows, error) = match networks("") {
        Ok(rows) => (rows, None),
        Err(code) => (vec![], Some(code)),
    };
    if !rows.iter().any(|r| r["connected"] == true) {
        if let Ok(p) = NetworkInformation::GetInternetConnectionProfile() {
            if p.IsWlanConnectionProfile().unwrap_or(false) {
                let name = p.ProfileName().unwrap_or_default().to_string();
                if !name.is_empty() {
                    rows.retain(|r| r["name"] != name);
                    rows.insert(0, json!({"name":name,"connected":true,"key":""}));
                }
            }
        }
    }
    json!({"rows":rows,"restricted":error==Some(5),"error":error.is_some()})
}
fn bluetooth() -> Result<Value, String> {
    let mut rows = Vec::new();
    let mut success = false;
    for (le, selector) in [
        (
            false,
            BluetoothDevice::GetDeviceSelectorFromPairingState(true),
        ),
        (
            true,
            BluetoothLEDevice::GetDeviceSelectorFromPairingState(true),
        ),
    ] {
        let Ok(selector) = selector else { continue };
        let Ok(list) = DeviceInformation::FindAllAsyncAqsFilter(&selector).and_then(|op| op.get())
        else {
            continue;
        };
        success = true;
        let active = HSTRING::from(format!(
            "({}) AND System.Devices.Aep.IsConnected:=System.StructuredQueryType.Boolean#True",
            selector
        ));
        let ids = DeviceInformation::FindAllAsyncAqsFilter(&active)
            .and_then(|op| op.get())
            .ok()
            .map(|all| {
                (0..all.Size().unwrap_or(0))
                    .filter_map(|i| all.GetAt(i).and_then(|d| d.Id()).ok())
                    .collect::<Vec<_>>()
            });
        for i in 0..list.Size().unwrap_or(0) {
            let Ok(device) = list.GetAt(i) else { continue };
            let name = device.Name().unwrap_or_default().to_string();
            if name.is_empty() {
                continue;
            }
            let connected = ids
                .as_ref()
                .and_then(|s| device.Id().ok().map(|id| s.contains(&id)));
            rows.push(json!({"name":name,"connected":connected,"le":le}));
        }
    }
    if !success {
        return Err("Не удалось получить список Bluetooth".into());
    }
    rows.sort_by_key(|r| (r["connected"] != true, r["name"].to_string()));
    Ok(json!({"rows":rows}))
}
fn run(action: &str, key: &str) -> Result<Value, String> {
    match action {
        "wifi" => Ok(wifi()),
        "bluetooth" => bluetooth(),
        "connect" if !key.is_empty() => networks(key)
            .map(|_| Value::Null)
            .map_err(|_| "Не удалось подключиться к сети".into()),
        "settings-wifi" | "settings-bluetooth" | "available" => {
            let target = match action {
                "settings-wifi" => "ms-settings:network-wifi",
                "available" => "ms-availablenetworks:",
                _ => "ms-settings:bluetooth",
            };
            if Uri::CreateUri(&HSTRING::from(target))
                .and_then(|uri| Launcher::LaunchUriAsync(&uri))
                .and_then(|op| op.get())
                .unwrap_or(false)
            {
                Ok(Value::Null)
            } else {
                Err("Не удалось открыть параметры Windows".into())
            }
        }
        _ => Err("Неизвестная команда".into()),
    }
}
#[tauri::command]
pub async fn wireless(action: String, key: String) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let init = unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_ok();
        let out = run(&action, &key);
        if init {
            unsafe { RoUninitialize() }
        }
        out
    })
    .await
    .map_err(|e| e.to_string())?
}
