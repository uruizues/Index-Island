//! User-initiated installs from the stable Flowseal release channel.
use crate::discovery::{digest, tg_version, zap_version, Found};
use serde_json::{json, Value};
use std::{
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
    time::Duration,
};
use tempfile::{tempdir_in, NamedTempFile};

type Result<T> = std::result::Result<T, String>;
const TG: &str = "TgWsProxy_windows.exe";
const IO: &str =
    "Не удалось записать файлы. Проверьте права, свободное место и закрыта ли программа.";
const BAD: &str = "Неподдерживаемый формат релиза Flowseal";
const NET: &str = "Нет ответа GitHub. Проверьте подключение или повторите позже.";
const HASH: &str = "Файл повреждён или SHA-256 не совпадает. Установка отменена.";
fn base() -> Result<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(|p| PathBuf::from(p).join("Index/Flowseal"))
        .ok_or(IO.into())
}
fn number(s: &str) -> Option<[u32; 3]> {
    if s.len() > 32 || !s.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return None;
    }
    let mut v = s.split('.');
    let nums = [
        v.next()?.parse().ok()?,
        v.next()?.parse().ok()?,
        v.next()?.parse().ok()?,
    ];
    v.next().is_none().then_some(nums)
}
fn get(url: &str, max: u64) -> Result<Vec<u8>> {
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(120)))
        .https_only(true)
        .build()
        .new_agent();
    let mut response = agent
        .get(url)
        .header("User-Agent", "Index-Island/0.12")
        .call()
        .map_err(|e| match e {
            ureq::Error::StatusCode(403 | 429) => {
                "GitHub ограничил число запросов. Повторите позже."
            }
            _ => NET,
        })?;
    response
        .body_mut()
        .with_config()
        .limit(max)
        .read_to_vec()
        .map_err(|_| NET.into())
}
struct Release {
    v: String,
    url: String,
    hash: String,
    size: u64,
    zap: bool,
}
impl Release {
    fn latest(zap: bool) -> Result<Self> {
        let repo = if zap {
            "zapret-discord-youtube"
        } else {
            "tg-ws-proxy"
        };
        let bytes = get(
            &format!("https://api.github.com/repos/Flowseal/{repo}/releases/latest"),
            1024 * 1024,
        )?;
        let data: Value = serde_json::from_slice(&bytes).map_err(|_| BAD)?;
        let tag = data["tag_name"].as_str().ok_or(BAD)?;
        let v = tag.strip_prefix('v').unwrap_or(tag);
        number(v).ok_or(BAD)?;
        let name = if zap {
            format!("{repo}-{v}.zip")
        } else {
            TG.into()
        };
        let a = data["assets"]
            .as_array()
            .ok_or(BAD)?
            .iter()
            .find(|a| a["name"] == name)
            .ok_or(BAD)?;
        let size = a["size"]
            .as_u64()
            .filter(|n| (1024..=96 * 1024 * 1024).contains(n))
            .ok_or(BAD)?;
        let hash = a["digest"]
            .as_str()
            .and_then(|s| s.strip_prefix("sha256:"))
            .filter(|s| s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit()))
            .ok_or(BAD)?;
        let url = format!("https://github.com/Flowseal/{repo}/releases/download/{tag}/{name}");
        if a["browser_download_url"] != url {
            return Err(BAD.into());
        }
        Ok(Self {
            v: v.into(),
            url,
            hash: hash.to_ascii_lowercase(),
            size,
            zap,
        })
    }
    fn download(&self) -> Result<Vec<u8>> {
        use sha2::{Digest, Sha256};
        let data = get(&self.url, self.size + 1)?;
        let hash: String = Sha256::digest(&data)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        if data.len() as u64 != self.size || hash != self.hash {
            return Err(HASH.into());
        }
        Ok(data)
    }
}
// Only accept regular files inside a newly-created empty staging directory.
fn extract(bytes: &[u8], dir: &Path, v: &str) -> Result<Value> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| BAD)?;
    if archive.len() > 1500 {
        return Err(BAD.into());
    }
    let prefix = format!("zapret-discord-youtube-{v}/");
    let mut hashes = json!({});
    let mut remaining = 128u64 * 1024 * 1024;
    for i in 0..archive.len() {
        let entry = archive.by_index(i).map_err(|_| BAD)?;
        if entry.is_symlink() || entry.enclosed_name().is_none() {
            return Err(BAD.into());
        }
        if entry.is_dir() {
            continue;
        }
        let rel = entry
            .name()
            .strip_prefix(&prefix)
            .unwrap_or(entry.name())
            .to_owned();
        if rel.contains(['\\', ':'])
            || rel
                .split('/')
                .any(|p| p.is_empty() || p.ends_with(['.', ' ']))
        {
            return Err(BAD.into());
        }
        let out = dir.join(&rel);
        if !out.starts_with(dir) || entry.size() > remaining {
            return Err(BAD.into());
        }
        fs::create_dir_all(out.parent().ok_or(BAD)?).map_err(|_| IO)?;
        let mut file = fs::File::create_new(&out).map_err(|_| IO)?;
        let size = entry.size();
        let n = std::io::copy(&mut entry.take(size + 1), &mut file).map_err(|_| BAD)?;
        if size != n {
            return Err(BAD.into());
        }
        remaining -= n;
        drop(file);
        if matches!(
            out.extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase()
                .as_str(),
            "bat" | "cmd" | "ps1" | "lua" | "exe" | "dll" | "sys"
        ) {
            hashes[&rel] = json!(digest(&out).ok_or(HASH)?);
        }
    }
    for k in ["service.bat", "bin/WinDivert.dll", "bin/WinDivert64.sys"] {
        if hashes[k].is_null() {
            return Err(BAD.into());
        }
    }
    if hashes["bin/winws.exe"].is_null() && hashes["bin/winws2.exe"].is_null() {
        return Err(BAD.into());
    }
    Ok(hashes)
}
fn record(path: &Path, data: &Value) -> Result<()> {
    let mut tmp = NamedTempFile::new_in(path.parent().ok_or(IO)?).map_err(|_| IO)?;
    tmp.write_all(data.to_string().as_bytes()).map_err(|_| IO)?;
    tmp.persist(path).map_err(|_| IO)?;
    Ok(())
}
fn load(path: &Path) -> Option<Value> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}
pub fn trusted_tg(file: &Path) -> Option<String> {
    let receipt = load(&base().ok()?.join("proxy.json"))?;
    let v = receipt["version"].as_str()?;
    number(v)?;
    if Path::new(receipt["path"].as_str()?) != file || receipt["hash"] != digest(file)? {
        return None;
    }
    Some(v.into())
}
pub fn managed_zap_version(dir: &Path) -> Option<Option<String>> {
    if dir.parent()? != base().ok()?.join("zapret") {
        return None;
    }
    Some(trusted_zap(dir))
}
fn trusted_zap(dir: &Path) -> Option<String> {
    let root = base().ok()?;
    let v = dir.file_name()?.to_str()?;
    number(v)?;
    if dir != root.join("zapret").join(v) {
        return None;
    }
    let receipt = load(&root.join(format!("zap-{v}.json")))?;
    let files = receipt.as_object()?;
    files.get("service.bat")?;
    for (name, hash) in files {
        if name.contains(['\\', ':'])
            || name.split('/').any(|p| p.is_empty() || p == "..")
            || *hash != digest(&dir.join(name))?
        {
            return None;
        }
    }
    Some(v.into())
}
pub fn managed() -> Option<(PathBuf, PathBuf)> {
    let root = base().ok()?;
    let zap = root.join("zapret");
    let newest = fs::read_dir(&zap)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_str()?.to_owned();
            Some((number(&name)?, e.path()))
        })
        .max_by_key(|e| e.0)
        .map(|e| e.1)
        .unwrap_or(zap);
    Some((newest, root.join("proxy").join(TG)))
}

fn install_zap(root: &Path, rel: &Release, data: &[u8]) -> Result<PathBuf> {
    let parent = root.join("zapret");
    fs::create_dir_all(&parent).map_err(|_| IO)?;
    let target = parent.join(&rel.v);
    let staging = tempdir_in(&parent).map_err(|_| IO)?;
    let hashes = extract(data, staging.path(), &rel.v)?;
    if target.exists() {
        return Err("Папка этой версии уже существует. Проверьте её содержимое.".into());
    }
    record(&root.join(format!("zap-{}.json", rel.v)), &hashes)?;
    fs::rename(staging.path(), &target).map_err(|_| IO)?;
    Ok(target)
}
fn install_proxy(
    root: &Path,
    path: &Path,
    rel: &Release,
    data: &[u8],
    old: Option<&str>,
) -> Result<()> {
    let parent = path.parent().ok_or(IO)?;
    fs::create_dir_all(parent).map_err(|_| IO)?;
    let mut tmp = NamedTempFile::new_in(parent).map_err(|_| IO)?;
    tmp.write_all(data).map_err(|_| IO)?;
    tmp.as_file().sync_all().map_err(|_| IO)?;
    if digest(tmp.path()).as_deref() != Some(&rel.hash) {
        return Err(HASH.into());
    }
    if let Some(v) = old {
        if tg_version(path).as_deref() != Some(v) {
            return Err(HASH.into());
        }
        let backup = tempdir_in(root).map_err(|_| IO)?;
        fs::copy(path, backup.path().join(TG)).map_err(|_| IO)?;
        fs::rename(
            backup.path(),
            root.join(format!(
                "proxy-backup-{v}-{}",
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis()
            )),
        )
        .map_err(|_| IO)?;
    } else if path.exists() {
        return Err("В целевой папке уже есть неизвестный файл.".into());
    }
    let receipt = root.join("proxy.json");
    let prev = load(&receipt);
    record(
        &receipt,
        &json!({"version":rel.v,"hash":rel.hash,"path":path}),
    )?;
    let ok = if old.is_some() {
        tmp.persist(path).is_ok()
    } else {
        tmp.persist_noclobber(path).is_ok()
    };
    if !ok {
        if let Some(v) = prev {
            record(&receipt, &v)?
        }
        return Err(IO.into());
    }
    Ok(())
}
pub fn pending(f: &Found) -> Option<(String, PathBuf)> {
    let (p, _) = managed()?;
    if f.zap.as_ref() == Some(&p) {
        return None;
    }
    let v = p.file_name()?.to_str()?;
    if number(v)?
        <= f.zap_version
            .as_deref()
            .and_then(number)
            .unwrap_or_default()
    {
        return None;
    }
    Some((v.into(), p))
}
pub fn run(zap: bool, settings: Value, f: &Found, active: bool) -> Result<Value> {
    let release = Release::latest(zap)?;
    let current = if zap { &f.zap_version } else { &f.tg_version };
    let newer = current.as_deref().and_then(number) < number(&release.v);
    if settings.is_null() {
        return Ok(
            json!({"version":release.v,"size":release.size,"hash":release.hash,"newer":newer}),
        );
    }
    if settings["hash"] != release.hash
        || settings["version"] != release.v
        || settings["current"] != json!(current)
        || !newer
    {
        return Err("Версия изменилась. Проверьте обновления ещё раз.".into());
    }
    if !zap && active {
        return Err("Сначала остановите TG WS Proxy.".into());
    }
    let bytes = release.download()?;
    let root = base()?;
    fs::create_dir_all(&root).map_err(|_| IO)?;
    if release.zap {
        let p = install_zap(&root, &release, &bytes)?;
        if zap_version(&p).as_deref() != Some(&release.v) {
            return Err(HASH.into());
        }
    } else {
        if crate::network::proxy_active() {
            return Err("Закройте прокси и повторите установку.".into());
        }
        let target = if current.is_some() {
            f.tg.clone().ok_or(IO)?
        } else {
            root.join("proxy").join(TG)
        };
        if current.is_some() && settings["path"] != json!(target) {
            return Err("Расположение прокси изменилось. Повторите поиск.".into());
        }
        install_proxy(&root, &target, &release, &bytes, current.as_deref())?;
    }
    Found::discover(true);
    Ok(Value::Null)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid() {
        assert!(number("../1.2.3").is_none());
        assert!(number("1.2.3.4").is_none());
        assert!(number("1.10.0") > number("1.9.9"));
        assert!(extract(b"bad", &std::env::temp_dir(), "1.0.0").is_err())
    }
    #[test]
    #[ignore]
    fn official() {
        let tmp = tempfile::tempdir().unwrap();
        for zap in [true, false] {
            let rel = Release::latest(zap).unwrap();
            let bytes = rel.download().unwrap();
            println!("Verified {} {} bytes", rel.v, bytes.len());
            if zap {
                let p = install_zap(tmp.path(), &rel, &bytes).unwrap();
                assert_eq!(zap_version(&p), Some(rel.v.clone()));
                assert!(install_zap(tmp.path(), &rel, &bytes).is_err());
            } else {
                let p = tmp.path().join("proxy").join(TG);
                install_proxy(tmp.path(), &p, &rel, &bytes, None).unwrap();
                assert_eq!(tg_version(&p), Some(rel.v.clone()));
                assert!(install_proxy(tmp.path(), &p, &rel, b"bad", Some(&rel.v)).is_err());
                install_proxy(tmp.path(), &p, &rel, &bytes, Some(&rel.v)).unwrap();
                assert_eq!(digest(&p), Some(rel.hash));
            }
        }
    }
}
