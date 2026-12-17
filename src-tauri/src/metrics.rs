use serde_json::{json, Value};
use std::{
    fs,
    io::{BufRead, BufReader, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::Mutex,
    time::SystemTime,
};
use windows::Win32::{
    Foundation::FILETIME,
    System::{
        SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
        Threading::GetSystemTimes,
    },
};

fn latest(dir: &Path, depth: u8, found: &mut Option<(SystemTime, PathBuf)>) {
    let Ok(files) = fs::read_dir(dir) else { return };
    for f in files.flatten() {
        let Ok(kind) = f.file_type() else { continue };
        if kind.is_dir() && depth > 0 {
            latest(&f.path(), depth - 1, found)
        } else if kind.is_file()
            && f.file_name().to_string_lossy().starts_with("rollout-")
            && f.path().extension().is_some_and(|x| x == "jsonl")
        {
            if let Ok(t) = f.metadata().and_then(|m| m.modified()) {
                if found.as_ref().is_none_or(|v| t > v.0) && user_session(&f.path()) {
                    *found = Some((t, f.path()))
                }
            }
        }
    }
}
fn user_session(path: &Path) -> bool {
    let Ok(f) = fs::File::open(path) else {
        return false;
    };
    let mut first = String::new();
    if BufReader::new(f).read_line(&mut first).is_err() {
        return false;
    }
    serde_json::from_str::<Value>(&first).is_ok_and(|v| {
        let src = &v["payload"]["source"];
        v["type"] == "session_meta"
            && src["subagent"].is_null()
            && !src
                .as_str()
                .is_some_and(|s| s.eq_ignore_ascii_case("subagent"))
    })
}

const KEYS: [&str; 4] = [
    "input_tokens",
    "cached_input_tokens",
    "output_tokens",
    "cache_write_input_tokens",
];
fn usage_fields(v: &Value) -> Option<[u64; 4]> {
    Some([
        v[KEYS[0]].as_u64()?,
        v[KEYS[1]].as_u64()?,
        v[KEYS[2]].as_u64()?,
        v[KEYS[3]].as_u64().unwrap_or_default(),
    ])
}
fn safe_slug(v: &Value) -> &str {
    v.as_str()
        .filter(|s| {
            (1..=80).contains(&s.len())
                && s.as_bytes()[0].is_ascii_alphanumeric()
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        })
        .unwrap_or_default()
}

fn model_slug(v: &Value) -> &str {
    const KNOWN: [&str; 7] = ["gpt-6.3-astra", "gpt-6.2-sol", "gpt-6.1-terra", "gpt-5.5", "gpt-5.4-mini", "gpt-5.4", "gpt-5.3-codex"];
    let model = safe_slug(v);
    for known in KNOWN {
        if model == known { return known; }
        if let Some(tail) = model.strip_prefix(known).and_then(|s| s.strip_prefix('-')) {
            let b = tail.as_bytes();
            if b.len() == 10 && b.iter().enumerate().all(|(i, x)| if i == 4 || i == 7 { *x == b'-' } else { x.is_ascii_digit() }) {
                return known;
            }
        }
    }
    ""
}
#[derive(Default)]
struct Usage {
    model: String,
    previous: [u64; 4],
    groups: std::collections::BTreeMap<(String, Option<bool>), [u64; 4]>,
    file: PathBuf,
    offset: u64,
    counts: Value,
}
impl Usage {
    fn record(&mut self, e: &Value) {
        let payload = &e["payload"];
        if e["type"] == "turn_context" {
            self.model = model_slug(&payload["model"]).to_owned();
            return;
        }
        if e["type"] != "event_msg" || payload["type"] != "token_count" {
            return;
        }
        let info = &payload["info"];
        let t = &info["total_token_usage"];
        let (Some(values), Some(total)) = (usage_fields(t), t["total_tokens"].as_u64()) else {
            return;
        };
        if values
            .iter()
            .zip(self.previous)
            .any(|(&new, prev)| new < prev)
        {
            self.previous = [0; 4];
            self.groups.clear();
        }
        let delta: [u64; 4] = std::array::from_fn(|i| values[i].saturating_sub(self.previous[i]));
        self.previous = values;
        if delta != [0; 4] {
            // Last usage is per request, but the cumulative difference can include
            // multiple requests. In that case a large sum cannot prove long context.
            let last = usage_fields(&info["last_token_usage"]);
            let long = if delta[0] <= 272_000 {
                Some(false)
            } else if last == Some(delta) {
                Some(true)
            } else {
                None
            };
            let part = self.groups.entry((self.model.clone(), long)).or_default();
            for i in 0..4 {
                part[i] = part[i].saturating_add(delta[i]);
            }
        }
        let groups = self.groups.iter().map(|((model, long), v)| json!({
            "model":model, "long":long, "input":v[0], "cached":v[1], "output":v[2], "write":v[3]
        })).collect::<Vec<_>>();
        self.counts = json!({
            "groups":groups, "total":total, "input":values[0], "cached":values[1],
            "output":values[2], "write":values[3], "stamp":e["timestamp"].as_str().filter(|s|
                s.len() <= 40 && s.bytes().all(|b| b.is_ascii_digit() || b"-T:+.Z".contains(&b)))
        });
    }

    fn update(&mut self, path: PathBuf) -> std::io::Result<()> {
        let mut file = fs::File::open(&path)?;
        if self.file != path || file.metadata()?.len() < self.offset {
            *self = Self {
                file: path,
                ..Self::default()
            };
        }
        file.seek(SeekFrom::Start(self.offset))?;
        let mut reader = BufReader::new(file);
        let mut line = Vec::new();
        loop {
            line.clear();
            let n = reader.read_until(b'\n', &mut line)?;
            if n == 0 || !line.ends_with(b"\n") {
                break;
            }
            self.offset += n as u64;
            // Do not parse unrelated dialogue, tool inputs or tool outputs.
            // Rollout record formats vary in key order and optional spaces.
            if ![
                b"\"token_count\"".as_slice(),
                b"\"turn_context\"".as_slice(),
            ]
            .iter()
            .any(|needle| line.windows(needle.len()).any(|part| part == *needle))
            {
                continue;
            }
            if let Ok(e) = serde_json::from_slice::<Value>(&line) {
                self.record(&e);
            }
        }
        Ok(())
    }
}
fn tokens() -> Option<Value> {
    static CACHE: Mutex<Option<Usage>> = Mutex::new(None);
    let base = std::env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("USERPROFILE").map(|v| PathBuf::from(v).join(".codex")))?;
    let mut found = None;
    latest(&base.join("sessions"), 3, &mut found);
    let mut cache = CACHE.lock().ok()?;
    let entry = cache.get_or_insert_with(Usage::default);
    entry.update(found?.1).ok()?;
    (!entry.counts.is_null()).then(|| entry.counts.clone())
}
fn ticks(t: FILETIME) -> u64 {
    (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64
}
fn cpu() -> Option<u64> {
    static LAST: Mutex<Option<(u64, u64)>> = Mutex::new(None);
    let (mut idle, mut k, mut u) = Default::default();
    unsafe { GetSystemTimes(Some(&mut idle), Some(&mut k), Some(&mut u)) }.ok()?;
    let total = ticks(k) + ticks(u);
    let idle = ticks(idle);
    let (prev, free) = LAST.lock().ok()?.replace((total, idle))?;
    let elapsed = total.saturating_sub(prev);
    Some(100 * elapsed.saturating_sub(idle.saturating_sub(free)) / elapsed.max(1))
}
#[tauri::command]
pub async fn metrics(include_usage: bool) -> Value {
    tauri::async_runtime::spawn_blocking(move ||{
 let mut m=MEMORYSTATUSEX{dwLength:std::mem::size_of::<MEMORYSTATUSEX>() as u32,..Default::default()};
 let ok=unsafe{GlobalMemoryStatusEx(&mut m)}.is_ok();
 json!({"cpu":cpu(),"ram":ok.then_some(m.dwMemoryLoad),"memory":m.ullTotalPhys,"free":m.ullAvailPhys,"tokens":if include_usage { tokens() } else { None }})
 }).await.unwrap_or_default()
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn usage(input: u64, cached: u64, output: u64, write: u64) -> Value {
        json!({"input_tokens":input, "cached_input_tokens":cached, "output_tokens":output,
            "cache_write_input_tokens":write, "total_tokens":input+output})
    }
    fn count(t: Value, last: Value) -> Value {
        json!({"type":"event_msg","payload":{"type":"token_count","info":{
            "total_token_usage":t,"last_token_usage":last}}})
    }

    #[test]
    fn synthetic_multi_model_usage_and_long_context() {
        let mut u = Usage::default();
        u.record(&json!({"type":"turn_context","payload":{"model":"gpt-6.3-astra"}}));
        u.record(&count(
            usage(272000, 1200, 40, 35),
            usage(272000, 1200, 40, 35),
        ));
        u.record(&count(
            usage(544001, 2400, 80, 70),
            usage(272001, 1200, 40, 35),
        ));
        u.record(&count(usage(900001, 2400, 84, 70), usage(200000, 0, 2, 0)));
        u.record(&json!({"type":"turn_context","payload":{"model":"gpt-5.4-mini"}}));
        let next = count(usage(900901, 2402, 85, 70), usage(900, 2, 1, 0));
        u.record(&next);
        u.record(&next); // Repeated snapshots do not double-charge.
        let groups = u.counts["groups"].as_array().unwrap();
        assert_eq!(groups.len(), 4);
        assert!(groups
            .iter()
            .any(|g| g["long"] == true && g["input"] == 272001));
        assert!(groups
            .iter()
            .any(|g| g["long"].is_null() && g["input"] == 356000));
        assert!(groups
            .iter()
            .any(|g| g["model"] == "gpt-5.4-mini" && g["input"] == 900));
        assert_eq!(
            groups
                .iter()
                .map(|g| g["input"].as_u64().unwrap())
                .sum::<u64>(),
            900901
        );
        assert_eq!(u.counts["write"], 70);
    }

    #[test]
    fn synthetic_incomplete_line_and_reset() {
        let folder = std::env::temp_dir().join(format!(
            "index-usage-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&folder).unwrap();
        let path = folder.join("rollout-fixture.jsonl");
        let body = count(usage(40, 1, 3, 0), usage(40, 1, 3, 0)).to_string();
        {
            let mut f = fs::File::create(&path).unwrap();
            writeln!(
                f,
                "{}",
                json!({"type":"session_meta","payload":{"source":"cli"}})
            )
            .unwrap();
            writeln!(
                f,
                "{}",
                json!({"type":"turn_context","payload":{"model":"gpt-5.4"}})
            )
            .unwrap();
            write!(f, "{body}").unwrap();
        }
        assert!(user_session(&path));
        let mut u = Usage::default();
        u.update(path.clone()).unwrap();
        assert!(u.counts.is_null());
        {
            let mut f = fs::OpenOptions::new().append(true).open(&path).unwrap();
            writeln!(f).unwrap();
            f.write_all(b"\xff\n").unwrap();
            writeln!(f, "{}", count(usage(10, 0, 1, 0), usage(10, 0, 1, 0))).unwrap();
        }
        u.update(path.clone()).unwrap();
        assert_eq!(u.counts["total"], 11);
        assert_eq!(u.counts["groups"][0]["input"], 10);
        assert_eq!(u.counts["groups"][0]["model"], "gpt-5.4");
        fs::remove_file(path).unwrap();
        fs::remove_dir(folder).unwrap();
    }
}
