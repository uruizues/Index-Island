use crate::discovery::{tg_version, zap_version, Found};
use serde_json::{json, Value};
use std::{
    env, fs,
    io::Write,
    mem::size_of,
    net::TcpListener,
    path::{Path, PathBuf},
    sync::Mutex,
};
use windows::{
    core::{w, HSTRING, PWSTR},
    Win32::{
        Foundation::{CloseHandle, HANDLE},
        Storage::FileSystem::{ReplaceFileW, REPLACE_FILE_FLAGS},
        System::{JobObjects::*, Services::*, Threading::*},
        UI::{
            Shell::ShellExecuteW,
            WindowsAndMessaging::{SW_HIDE, SW_SHOWNORMAL},
        },
    },
};

type Reply<T> = Result<T, String>;
fn tg_config(file: &Path) -> Reply<PathBuf> {
    let portable = file
        .parent()
        .ok_or("Не найдена папка прокси")?
        .join("TgWsProxy_data");
    if portable.is_dir() {
        return Ok(portable.join("config.json"));
    }
    env::var_os("APPDATA")
        .map(|v| PathBuf::from(v).join("TgWsProxy/config.json"))
        .ok_or_else(|| "Не найдена папка TgWsProxy".into())
}
fn read_config(file: &Path) -> Reply<Value> {
    let bytes = fs::read(tg_config(file)?)
        .map_err(|_| "Не найден config.json. Сначала запустите TgWsProxy.")?;
    let data: Value = serde_json::from_slice(&bytes).map_err(|_| "Ошибка чтения config.json")?;
    if !data.is_object() {
        return Err("Неизвестный формат настроек".into());
    }
    Ok(data)
}
fn update_config(cfg: &mut Value, settings: &Value) -> Reply<()> {
    for (name, min, max) in [
        ("port", 1024, 65535),
        ("buf_kb", 4, 4096),
        ("pool_size", 0, 64),
    ] {
        let n = settings[name]
            .as_u64()
            .filter(|v| *v >= min && *v <= max)
            .ok_or_else(|| format!("{name} · допустимо от {min} до {max}"))?;
        cfg[name] = json!(n);
    }
    for k in ["h2", "check_updates", "verbose", "cfproxy"] {
        cfg[k] = json!(settings[k]
            .as_bool()
            .ok_or("Неверное значение переключателя")?);
    }
    Ok(())
}
fn save_config(file: &Path, settings: &Value) -> Reply<()> {
    let path = tg_config(file)?;
    let mut cfg = read_config(file)?;
    update_config(&mut cfg, settings)?;
    let next = path.with_extension(format!("index-{}.tmp", std::process::id()));
    let mut file = fs::File::create_new(&next).map_err(|_| "Не удалось создать временный файл")?;
    let result = (|| -> Reply<()> {
        file.write_all(&serde_json::to_vec_pretty(&cfg).unwrap())
            .and_then(|_| file.sync_all())
            .map_err(|_| "Ошибка записи настроек")?;
        drop(file);
        unsafe {
            ReplaceFileW(
                &HSTRING::from(path.as_path()),
                &HSTRING::from(next.as_path()),
                None,
                REPLACE_FILE_FLAGS(0),
                None,
                None,
            )
        }
        .map_err(|_| "Не удалось сохранить config.json".to_string())
    })();
    if result.is_err() {
        let _ = fs::remove_file(next);
    }
    result
}
pub fn proxy_active() -> bool {
    unsafe {
        match OpenMutexW(
            SYNCHRONIZATION_SYNCHRONIZE,
            false,
            w!("Local\\TgWsProxy_SingleInstance"),
        ) {
            Ok(h) => {
                let _ = CloseHandle(h);
                true
            }
            Err(_) => false,
        }
    }
}
// Hold only the job created for our own launcher. Never stop an externally started proxy.
struct Job(std::os::windows::io::OwnedHandle);
impl Job {
    fn raw(&self) -> HANDLE {
        use std::os::windows::io::AsRawHandle;
        HANDLE(self.0.as_raw_handle())
    }
    fn active(&self) -> bool {
        let mut info = JOBOBJECT_BASIC_ACCOUNTING_INFORMATION::default();
        unsafe {
            QueryInformationJobObject(
                self.raw(),
                JobObjectBasicAccountingInformation,
                (&mut info as *mut JOBOBJECT_BASIC_ACCOUNTING_INFORMATION).cast(),
                size_of::<JOBOBJECT_BASIC_ACCOUNTING_INFORMATION>() as u32,
                None,
            )
        }
        .is_ok()
            && info.ActiveProcesses > 0
    }
    fn stop(&self) -> Reply<()> {
        unsafe { TerminateJobObject(self.raw(), 0) }
            .map_err(|_| "Не удалось остановить TgWsProxy".into())
    }
}
fn launch_proxy(path: &Path) -> Reply<Job> {
    use std::os::windows::io::FromRawHandle;
    if tg_config(path)?.exists() {
        let cfg = read_config(path)?;
        if cfg["host"] != "127.0.0.1" {
            return Err("Для запуска из Index выберите 127.0.0.1 в TgWsProxy".into());
        }
        let port = cfg["port"]
            .as_u64()
            .filter(|v| *v > 0 && *v <= 65535)
            .ok_or("Проверьте порт")?;
        TcpListener::bind(("127.0.0.1", port as u16))
            .map_err(|_| "Порт занят. Выберите другой порт.")?;
    }
    let file = HSTRING::from(path);
    let cwd = HSTRING::from(path.parent().unwrap());
    let mut proc = PROCESS_INFORMATION::default();
    let startup = STARTUPINFOW {
        cb: size_of::<STARTUPINFOW>() as u32,
        ..Default::default()
    };
    unsafe {
        let raw =
            CreateJobObjectW(None, None).map_err(|_| "Не удалось создать группу процессов")?;
        let job = Job(std::os::windows::io::OwnedHandle::from_raw_handle(raw.0));
        CreateProcessW(
            &file,
            PWSTR::null(),
            None,
            None,
            false,
            CREATE_SUSPENDED,
            None,
            &cwd,
            &startup,
            &mut proc,
        )
        .map_err(|_| "Не удалось запустить TgWsProxy")?;
        let ok = AssignProcessToJobObject(raw, proc.hProcess).is_ok()
            && ResumeThread(proc.hThread) != u32::MAX;
        if !ok {
            let _ = TerminateProcess(proc.hProcess, 1);
        }
        let _ = CloseHandle(proc.hThread);
        let _ = CloseHandle(proc.hProcess);
        if !ok {
            return Err("Запуск отменён, процесс недоступен для управления".into());
        }
        Ok(job)
    }
}
fn shell(file: &Path, args: &str, elevated: bool, visible: bool) -> Reply<()> {
    let verb = if elevated { w!("runas") } else { w!("open") };
    let cwd = HSTRING::from(file.parent().ok_or("Не найдена папка")?);
    let result = unsafe {
        ShellExecuteW(
            None,
            verb,
            &HSTRING::from(file),
            &HSTRING::from(args),
            &cwd,
            if visible { SW_SHOWNORMAL } else { SW_HIDE },
        )
    };
    if result.0 as isize <= 32 {
        return Err("Запуск отменён или нет доступа".into());
    }
    Ok(())
}
fn zap_state() -> &'static str {
    unsafe {
        let Ok(manager) = OpenSCManagerW(None, None, SC_MANAGER_CONNECT) else {
            return "unknown";
        };
        let service = OpenServiceW(manager, w!("zapret"), SERVICE_QUERY_STATUS);
        let _ = CloseServiceHandle(manager);
        let Ok(service) = service else {
            return "missing";
        };
        let mut state = SERVICE_STATUS::default();
        let result = QueryServiceStatus(service, &mut state);
        let _ = CloseServiceHandle(service);
        if result.is_err() {
            return "unknown";
        }
        match state.dwCurrentState {
            SERVICE_RUNNING => "running",
            SERVICE_STOPPED => "stopped",
            _ => "pending",
        }
    }
}
fn toggle_flag(root: &Path, game: bool) -> Reply<()> {
    let path = root.join(if game {
        "utils/game_filter.enabled"
    } else {
        "utils/check_updates.enabled"
    });
    let backup = path.with_extension("index-disabled");
    if path.exists() && backup.exists() {
        return Err("Обнаружены две версии настройки. Используйте service.bat".into());
    }
    let result = if path.exists() {
        fs::rename(&path, &backup)
    } else if backup.exists() {
        fs::rename(&backup, &path)
    } else {
        fs::File::create_new(&path).and_then(|mut f| {
            f.write_all(if game {
                b"mode=all\r\ntcp=1024-65535\r\nudp=1024-65535\r\n"
            } else {
                b"ENABLED\r\n"
            })
        })
    };
    result.map_err(|_| "Не удалось изменить настройку Zapret".into())
}
fn zap_info(found: &Found) -> Value {
    let Some(root) = found.zap.as_deref() else {
        return json!({"installed":false,"state":zap_state(),"strategy":found.strategy});
    };
    let game = fs::read_to_string(root.join("utils/game_filter.enabled"))
        .ok()
        .map(|v| {
            v.lines()
                .find_map(|s| s.strip_prefix("mode="))
                .unwrap_or("all")
                .to_owned()
        });
    json!({"state":zap_state(),"version":found.zap_version,"strategy":found.strategy,"installed":found.zap_version.is_some(),"path":root,"updates":root.join("utils/check_updates.enabled").is_file(),"game":game})
}
fn tg_info(found: &Found, running: bool, managed: bool) -> Value {
    let cfg = found
        .tg
        .as_deref()
        .filter(|_| found.tg_version.is_some())
        .and_then(|f| read_config(f).ok())
        .unwrap_or_default();
    json!({"running":running,"managed":managed,"installed":found.tg_version.is_some(),"version":found.tg_version,"path":found.tg,"configured":cfg.is_object(),"port":cfg["port"],"pool_size":cfg["pool_size"],"buf_kb":cfg["buf_kb"],"cfproxy":cfg["cfproxy"],"h2":cfg["h2"],"check_updates":cfg["check_updates"],"verbose":cfg["verbose"]})
}
fn telegram(file: &Path) -> Reply<()> {
    let cfg = read_config(file)?;
    if cfg["host"] != "127.0.0.1" {
        return Err("Проверьте локальный адрес прокси".into());
    }
    let port = cfg["port"]
        .as_u64()
        .filter(|v| *v <= 65535 && *v > 0)
        .ok_or("Проверьте порт")?;
    let secret = cfg["secret"]
        .as_str()
        .filter(|v| v.len() == 32 && v.bytes().all(|c| c.is_ascii_hexdigit()))
        .ok_or("Проверьте настройки в TgWsProxy")?;
    let url = HSTRING::from(format!(
        "tg://proxy?server=127.0.0.1&port={port}&secret=dd{secret}"
    ));
    if unsafe { ShellExecuteW(None, w!("open"), &url, None, None, SW_SHOWNORMAL) }.0 as isize <= 32
    {
        return Err("Не найден обработчик Telegram".into());
    }
    Ok(())
}
fn perform(action: &str, settings: Value) -> Reply<Value> {
    static JOB: Mutex<Option<Job>> = Mutex::new(None);
    let mut job = JOB.lock().map_err(|_| "Повторите действие")?;
    let managed = job.as_ref().is_some_and(Job::active);
    if !managed {
        *job = None
    }
    let active = managed || proxy_active();
    let found = Found::discover(matches!(
        action,
        "rescan" | "zap-release" | "tg-release" | "zap-new"
    ));
    if matches!(action, "zap-release" | "tg-release") {
        return crate::installer::run(action == "zap-release", settings, &found, active);
    }
    if action == "zap-new" {
        let (v, p) = crate::installer::pending(&found).ok_or("Повторите поиск")?;
        if zap_version(&p) != Some(v) {
            return Err("Проверка новой версии не пройдена".into());
        }
        shell(&p.join("service.bat"), "", false, true)?;
        return Ok(Value::Null);
    }
    if action == "read" || action == "rescan" {
        let mut zap = zap_info(&found);
        zap["pending"] = json!(crate::installer::pending(&found).map(|p| p.0));
        return Ok(json!({"zap":zap,"tg":tg_info(&found,active,managed)}));
    }
    if action == "zap-site" || action == "tg-site" {
        let target = if action == "zap-site" {
            "https://github.com/Flowseal/zapret-discord-youtube"
        } else {
            "https://github.com/Flowseal/tg-ws-proxy"
        };
        let h = HSTRING::from(target);
        if unsafe { ShellExecuteW(None, w!("open"), &h, None, None, SW_SHOWNORMAL) }.0 as isize
            <= 32
        {
            return Err("Не удалось открыть GitHub".into());
        }
        return Ok(Value::Null);
    }
    if action == "tg-stop" && managed {
        job.as_ref().unwrap().stop()?;
        *job = None;
        return Ok(Value::Null);
    }
    let error = "Действие недоступно. Проверьте состояние приложения.";
    let changed = "Файлы изменились или не совпадают с поддерживаемым релизом. Повторите поиск.";
    if action.starts_with("zap-") {
        let root = found.zap.as_deref().ok_or("Не найдена папка Zapret")?;
        if action == "zap-folder" {
            shell(root, "", false, true)?;
            return Ok(Value::Null);
        }
        if found.zap_version.is_none() || zap_version(root) != found.zap_version {
            return Err(changed.into());
        }
        let system = Path::new(r"C:\Windows\System32");
        match action{
 "zap-start" if found.service=>shell(&system.join("sc.exe"),"start zapret",true,false)?,
 "zap-stop" if found.service=>shell(&system.join("sc.exe"),"stop zapret",true,false)?,
 "zap-restart" if found.service=>shell(&system.join(r"WindowsPowerShell\v1.0\powershell.exe"),"-NoProfile -NonInteractive -Command \"Restart-Service -Name zapret -ErrorAction Stop\"",true,false)?,
 "zap-manager"=>shell(&root.join("service.bat"),"",false,true)?,
 "zap-game"|"zap-updates"=>toggle_flag(root,action=="zap-game")?,
 _=>return Err(error.into())
 }
    } else {
        let file = found.tg.as_deref().ok_or("Файл TgWsProxy не найден")?;
        if found.tg_version.is_none() || tg_version(file) != found.tg_version {
            return Err(changed.into());
        }
        match action {
            "tg-start" if !active => *job = Some(launch_proxy(file)?),
            "tg-save" if !active => save_config(file, &settings)?,
            "tg-link" if active => telegram(file)?,
            "tg-folder" => shell(tg_config(file)?.parent().unwrap(), "", false, true)?,
            _ => return Err(error.into()),
        }
    }
    Ok(Value::Null)
}
#[tauri::command]
pub async fn network_tools(action: String, settings: Value) -> Reply<Value> {
    tauri::async_runtime::spawn_blocking(move || perform(&action, settings))
        .await
        .map_err(|e| e.to_string())?
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings() {
        let mut cfg = json!({"secret":"not-a-real-secret","custom":true,"port":1443});
        let mut opts = json!({"port":2345,"pool_size":4,"buf_kb":256,"h2":true,"cfproxy":false,"check_updates":true,"verbose":false,"secret":"changed"});
        update_config(&mut cfg, &opts).unwrap();
        assert_eq!(cfg["secret"], "not-a-real-secret");
        assert_eq!(cfg["port"], 2345);
        assert_eq!(cfg["custom"], true);
        opts["port"] = json!(0);
        assert!(update_config(&mut cfg, &opts).is_err());
        assert!(perform("other", Value::Null).is_err());
    }
    #[test]
    #[ignore = "uses the local installs in read-only mode"]
    fn installed() {
        let data = perform("read", Value::Null).unwrap();
        assert!(data["tg"].get("secret").is_none());
        assert_eq!(data["tg"]["configured"], true);
        assert_eq!(data["zap"]["installed"], true);
        println!(
            "Service {} · version {} · proxy active {} · proxy version {}",
            data["zap"]["state"],
            data["zap"]["version"],
            data["tg"]["running"],
            data["tg"]["version"]
        );
    }
}
