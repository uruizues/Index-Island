//! Locate external tools without starting them or recursively walking user drives.
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::Read,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant},
};
use windows::{
    core::{GUID, PWSTR},
    Win32::{
        Foundation::CloseHandle,
        Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT,
        System::{Com::CoTaskMemFree, Diagnostics::ToolHelp::*, Threading::*},
        UI::Shell::*,
    },
};
use winreg::{
    enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE},
    RegKey,
};

// SHA-256 from the official Flowseal Windows releases. No lookup is sent over the network.
const TG: &[(&str, &str)] = &[
    (
        "1.12.0",
        "859575ced24c65fadfa189bef8c75611f3f0a149633e553320434625fa84d67a",
    ),
    (
        "1.11.4",
        "454205cbcf76f333934108d893b58a528373bce8096624e27f0b6dc16eea660f",
    ),
    (
        "1.11.3",
        "36ec2d018065c9fc836402c35b5359f6791a40ba8e6173dc44b8a84da4b8bb7c",
    ),
    (
        "1.11.2",
        "54acaa989858dd0f90eca3d18a93125fac3d8f702fc25cff8900d6098f725853",
    ),
    (
        "1.11.1",
        "b11232956820b449348e51452c2d9ea2e441679b2e40053825b8e878689f51ab",
    ),
    (
        "1.11.0",
        "ce851d1be75841ee5691c3f3469509e1e903673de6f8fc53751972c0f0de0702",
    ),
];
const ZAP: &[(&str, &str)] = &[
    (
        "2.0.0",
        "b3882e9b22b4015c0415cf7a6541a9c9378e4e86f43ed3a3f82c5cf396f01acb",
    ),
    (
        "1.10.4",
        "968cca9bd0ae685f0dababeb75cb9181950da3b64fd4948fb53ee39291baf413",
    ),
    (
        "1.10.3",
        "3a4a22f8e8d6f337e22f17d0dd5bec38a99ba268843643f6400851fc41f823b3",
    ),
];
pub fn digest(file: &Path) -> Option<String> {
    let mut f = fs::File::open(file).ok()?;
    let meta = f.metadata().ok()?;
    if !meta.is_file() || meta.len() > 96 * 1024 * 1024 {
        return None;
    }
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = f.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Some(
        hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
    )
}
fn version(file: &Path, entries: &'static [(&str, &str)]) -> Option<String> {
    let hash = digest(file)?;
    entries
        .iter()
        .find(|(_, h)| *h == hash)
        .map(|p| p.0.to_owned())
}
pub fn tg_version(file: &Path) -> Option<String> {
    version(file, TG).or_else(|| crate::installer::trusted_tg(file))
}
pub fn zap_version(dir: &Path) -> Option<String> {
    if let Some(result) = crate::installer::managed_zap_version(dir) {
        return result;
    }
    let v = version(&dir.join("service.bat"), ZAP)?;
    let v2 = v == "2.0.0";
    let (exe, expected, dll) = if v2 {
        (
            "winws2.exe",
            "9f25492575ff7c3f9e0d6211daac85704c309a0ca695423f0276d9ebde3156aa",
            "16abd6a029e65557c6a309bea7b13bf81fff4e193567582e1cddbf6719f323e0",
        )
    } else {
        (
            "winws.exe",
            "affb4f69d2ea302a7abccd5325d81826e140ddae014f1e070bc4a6c0dd555188",
            "c1e060ee19444a259b2162f8af0f3fe8c4428a1c6f694dce20de194ac8d7d9a2",
        )
    };
    for (name, hash) in [
        (exe, expected),
        ("WinDivert.dll", dll),
        (
            "WinDivert64.sys",
            "8da085332782708d8767bcace5327a6ec7283c17cfb85e40b03cd2323a90ddc2",
        ),
        (
            "cygwin1.dll",
            "103104a52e5293ce418944725df19e2bf81ad9269b9a120d71d39028e821499b",
        ),
    ] {
        if digest(&dir.join("bin").join(name)).as_deref() != Some(hash) {
            return None;
        }
    }
    Some(v)
}
fn command_path(cmd: &str) -> Option<PathBuf> {
    let s = cmd.trim().trim_start_matches('"');
    let end = s.to_ascii_lowercase().find(".exe")? + 4;
    let file = PathBuf::from(&s[..end]);
    local(&file).then_some(file)
}
fn local(p: &Path) -> bool {
    p.is_absolute() && !p.as_os_str().to_string_lossy().starts_with(r"\\")
}
fn known(guid: &GUID) -> Option<PathBuf> {
    unsafe {
        let ptr = SHGetKnownFolderPath(guid, KF_FLAG_DONT_VERIFY, None).ok()?;
        let name = ptr.to_string().ok();
        CoTaskMemFree(Some(ptr.0.cast()));
        name.map(PathBuf::from)
    }
}
fn tg_name(s: &str) -> bool {
    let s = s.to_ascii_lowercase();
    (s.starts_with("tgwsproxy") || s.starts_with("tg-ws-proxy"))
        && s.ends_with(".exe")
        && !s.ends_with("_oldtgws.exe")
}
fn running() -> Vec<PathBuf> {
    let mut found = Vec::new();
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return found;
        };
        let mut p = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut more = Process32FirstW(snapshot, &mut p);
        while more.is_ok() {
            let end = p
                .szExeFile
                .iter()
                .position(|v| *v == 0)
                .unwrap_or(p.szExeFile.len());
            let name = String::from_utf16_lossy(&p.szExeFile[..end]).to_ascii_lowercase();
            if tg_name(&name) || matches!(name.as_str(), "winws.exe" | "winws2.exe") {
                if let Ok(h) =
                    OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, p.th32ProcessID)
                {
                    let mut buf = [0u16; 2048];
                    let mut len = buf.len() as u32;
                    if QueryFullProcessImageNameW(
                        h,
                        PROCESS_NAME_WIN32,
                        PWSTR(buf.as_mut_ptr()),
                        &mut len,
                    )
                    .is_ok()
                    {
                        found.push(PathBuf::from(String::from_utf16_lossy(
                            &buf[..len as usize],
                        )));
                    }
                    let _ = CloseHandle(h);
                }
            }
            more = Process32NextW(snapshot, &mut p);
        }
        let _ = CloseHandle(snapshot);
    }
    found
}
#[derive(Default, Clone)]
pub struct Found {
    pub zap: Option<PathBuf>,
    pub tg: Option<PathBuf>,
    pub zap_version: Option<String>,
    pub tg_version: Option<String>,
    pub service: bool,
    pub strategy: String,
}
impl Found {
    fn add_zap(&mut self, dir: &Path) {
        if self.zap_version.is_some()
            || !local(dir)
            || !dir.join("service.bat").is_file()
            || !dir.join("bin").is_dir()
        {
            return;
        }
        let v = zap_version(dir);
        if self.zap.is_none() || v.is_some() {
            self.zap = Some(dir.to_owned());
            self.zap_version = v
        }
    }
    fn add_tg(&mut self, file: &Path) {
        if self.tg_version.is_some() || !local(file) || !file.is_file() {
            return;
        }
        let v = tg_version(file);
        if self.tg.is_none() || v.is_some() {
            self.tg = Some(file.to_owned());
            self.tg_version = v
        }
    }
    fn folder(&mut self, dir: &Path, depth: u8) {
        if !local(dir) || self.complete() {
            return;
        }
        if !self.service {
            self.add_zap(dir)
        }
        let Ok(files) = fs::read_dir(dir) else { return };
        let mut dirs = vec![];
        let mut executables = vec![];
        for entry in files.flatten() {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if !(tg_name(&name)
                || name.contains("zapret")
                || name.contains("tgwsproxy")
                || name.contains("tg-ws-proxy")
                || matches!(
                    name.as_str(),
                    "tools" | "programs" | "flowseal" | "apps" | "software"
                ))
            {
                continue;
            }
            let Ok(m) = entry.metadata() else { continue };
            if m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
                continue;
            }
            if m.is_file() && tg_name(&name) {
                executables.push(entry.path())
            } else if depth > 0 && m.is_dir() {
                dirs.push(entry.path())
            }
        }
        executables.sort();
        dirs.sort();
        for p in executables {
            self.add_tg(&p)
        }
        for p in dirs.into_iter().rev() {
            self.folder(&p, depth - 1)
        }
    }
    fn complete(&self) -> bool {
        (self.service || self.zap_version.is_some()) && self.tg_version.is_some()
    }
    fn scan() -> Self {
        let mut f = Self::default();
        if let Ok(key) = RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey(r"SYSTEM\CurrentControlSet\Services\zapret")
        {
            f.service = true;
            f.strategy = key.get_value("zapret-discord-youtube").unwrap_or_default();
            if let Ok(image) = key.get_value::<String, _>("ImagePath") {
                if let Some(exe) = command_path(&image) {
                    if let Some(dir) = exe.parent().and_then(Path::parent) {
                        f.add_zap(dir)
                    }
                }
            }
        }
        for path in running() {
            if tg_name(&path.file_name().unwrap_or_default().to_string_lossy()) {
                f.add_tg(&path)
            } else if !f.service {
                if let Some(dir) = path.parent().and_then(Path::parent) {
                    f.add_zap(dir)
                }
            }
        }
        if let Some((zap, tg)) = crate::installer::managed() {
            if !f.service {
                f.add_zap(&zap)
            }
            f.add_tg(&tg)
        }
        if let Ok(key) = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run")
        {
            if let Ok(cmd) = key.get_value::<String, _>("TgWsProxy") {
                if let Some(path) = command_path(&cmd) {
                    f.add_tg(&path)
                }
            }
        }
        if let Ok(exe) = env::current_exe() {
            if let Some(dir) = exe.parent() {
                f.folder(dir, 3)
            }
        }
        for id in [
            &FOLDERID_Desktop,
            &FOLDERID_Downloads,
            &FOLDERID_LocalAppData,
            &FOLDERID_RoamingAppData,
            &FOLDERID_ProgramFiles,
            &FOLDERID_ProgramFilesX86,
            &FOLDERID_Documents,
        ] {
            if f.complete() {
                break;
            }
            if let Some(path) = known(id) {
                f.folder(&path, 3)
            }
        }
        if let Some(home) = env::var_os("USERPROFILE") {
            let root = PathBuf::from(home);
            for dir in [
                root.join("Desktop"),
                root.join("Downloads"),
                root.join("Tools"),
                root,
            ] {
                f.folder(&dir, 2)
            }
        }
        if let Some(drive) = env::var_os("SystemDrive") {
            f.folder(&PathBuf::from(drive).join(r"\"), 2)
        }
        f
    }
    pub fn discover(force: bool) -> Self {
        static CACHE: Mutex<Option<(Instant, Found)>> = Mutex::new(None);
        let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
        if !force {
            if let Some((at, found)) = &*cache {
                if at.elapsed() < Duration::from_secs(90)
                    && found.tg.as_ref().is_none_or(|p| p.is_file())
                    && found
                        .zap
                        .as_ref()
                        .is_none_or(|p| p.join("service.bat").is_file())
                {
                    return found.clone();
                }
            }
        }
        let result = Self::scan();
        *cache = Some((Instant::now(), result.clone()));
        result
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parsing() {
        assert_eq!(
            command_path(r#""D:\Apps with space\zapret\bin\winws2.exe" --x"#).unwrap(),
            PathBuf::from(r"D:\Apps with space\zapret\bin\winws2.exe")
        );
        assert_eq!(
            command_path(r"D:\Tools\TgWsProxy_windows.exe --portable").unwrap(),
            PathBuf::from(r"D:\Tools\TgWsProxy_windows.exe")
        );
        assert!(command_path(r"\\network\other.exe").is_none());
        assert!(!tg_name("tgwsproxy_oldtgws.exe"));
        assert!(tg_name("TgWsProxy_windows (1).exe"));
        for (_, h) in TG.iter().chain(ZAP.iter()) {
            assert_eq!(h.len(), 64)
        }
    }
}
