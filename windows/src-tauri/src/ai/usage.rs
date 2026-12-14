//! Settings › Usage, the Windows side of the Mac's `UsageLimits` (0.6.8): how much of their
//! plans' limits the AIs EditR runs have used, the 5-hour and weekly windows of Claude and
//! ChatGPT plans and Antigravity's weekly one. Claude Code reports its windows while it answers;
//! Codex answers a limits request from its app server and Antigravity `agy usage --json`, neither
//! of which runs a model, so reading them costs nothing. Each counts the account's use anywhere.
//! The latest figures are kept in `usage-limits.json` in the support folder, with when they were
//! seen. Nothing is sent anywhere.
use super::tools::{Kind, Tool};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Stdio;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Window {
    /// From 0 to 1.
    pub used: f64,
    /// When it resets, in seconds since 1970.
    #[serde(default)]
    pub resets: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reading {
    #[serde(default)]
    pub five_hour: Option<Window>,
    #[serde(default)]
    pub weekly: Option<Window>,
    /// When it was seen, in seconds since 1970.
    pub seen: f64,
    /// The plan the AI says the account is on, when it says, as the Mac names plans.
    #[serde(default)]
    pub plan: Option<String>,
    /// Further limits, such as another group of models in Antigravity, by name.
    #[serde(default)]
    pub others: BTreeMap<String, Window>,
}

impl Reading {
    fn any(&self) -> bool {
        self.five_hour.is_some() || self.weekly.is_some() || !self.others.is_empty()
    }
}

fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0., |d| d.as_secs_f64())
}
fn number(v: &Value) -> Option<f64> {
    v.as_f64()
        .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
}
fn window(used: f64, resets: Option<f64>) -> Window {
    Window {
        used: used.clamp(0., 1.),
        resets,
    }
}

/// Claude Code's `rate_limit_event` in its stream-json output, the last one if several.
pub fn claude_reading(jsonl: &str, seen: f64) -> Option<Reading> {
    let mut found = None;
    for line in jsonl.lines().filter(|l| l.contains("rate_limit_event")) {
        let Ok(event) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if event["type"] != "rate_limit_event" {
            continue;
        }
        let info = &event["rate_limit_info"];
        let get = |name: &str| -> Option<Window> {
            let w = &info["unifiedWindows"][name];
            if let Some(used) = number(&w["utilization"]) {
                return Some(window(used, number(&w["resetsAt"])));
            }
            // Older reports carry one window at a time.
            (info["rateLimitType"] == name)
                .then(|| number(&info["utilization"]))
                .flatten()
                .map(|used| window(used, number(&info["resetsAt"])))
        };
        let reading = Reading {
            five_hour: get("five_hour"),
            weekly: get("seven_day"),
            seen,
            ..Default::default()
        };
        if reading.any() {
            found = Some(reading);
        }
    }
    found
}

/// Codex's answer to `account/rateLimits/read`: primary and secondary windows, and the plan.
pub fn codex_reading(line: &str, seen: f64) -> Option<Reading> {
    let event: Value = serde_json::from_str(line).ok()?;
    if number(&event["id"]) != Some(2.) {
        return None;
    }
    let limits = &event["result"]["rateLimits"];
    let mut reading = Reading {
        seen,
        ..Default::default()
    };
    for key in ["primary", "secondary"] {
        let w = &limits[key];
        let Some(percent) = number(&w["usedPercent"]) else {
            continue;
        };
        let found = window(percent / 100., number(&w["resetsAt"]));
        // Windows are told apart by their length: five hours, or a week.
        let minutes = number(&w["windowDurationMins"]).unwrap_or(if key == "primary" {
            300.
        } else {
            10_080.
        });
        if minutes < 1_440. {
            reading.five_hour = Some(found);
        } else {
            reading.weekly = Some(found);
        }
    }
    reading.plan = match limits["planType"]
        .as_str()
        .map(str::to_lowercase)
        .as_deref()
    {
        Some("free") => Some("chatgptFree".into()),
        Some("plus") => Some("chatgptPlus".into()),
        Some("pro") => Some("chatgptPro".into()),
        Some("business" | "team" | "enterprise" | "edu") => Some("chatgptBusiness".into()),
        _ => None,
    };
    (reading.five_hour.is_some() || reading.weekly.is_some()).then_some(reading)
}

/// `agy usage --json`: groups of models, each with buckets of what's left. The first group is the
/// main one; others are listed by name.
pub fn antigravity_reading(json: &str, seen: f64) -> Option<Reading> {
    let root: Value = serde_json::from_str(json.trim()).ok()?;
    let groups = root["command"]["data"]["groups"].as_array()?;
    let mut reading = Reading {
        seen,
        ..Default::default()
    };
    for (index, group) in groups.iter().enumerate() {
        for bucket in group["buckets"].as_array().into_iter().flatten() {
            let Some(left) = number(&bucket["remaining_fraction"]) else {
                continue;
            };
            let resets = bucket["reset_time"].as_str().and_then(seconds_of);
            let found = window(1. - left, resets);
            let span = bucket["window"].as_str().unwrap_or("").to_lowercase();
            if index == 0 && span == "weekly" && reading.weekly.is_none() {
                reading.weekly = Some(found);
            } else if index == 0 && span.contains("hour") && reading.five_hour.is_none() {
                reading.five_hour = Some(found);
            } else {
                let name = [group["name"].as_str(), bucket["name"].as_str()]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(" · ")
                    .replace(" Remaining", "");
                reading.others.insert(name, found);
            }
        }
    }
    reading.any().then_some(reading)
}

/// An RFC 3339 time, such as `2026-12-20T00:00:00Z` or `…+05:30`, in seconds since 1970.
fn seconds_of(text: &str) -> Option<f64> {
    let (date, time) = text.trim().split_once(['T', 't', ' '])?;
    let mut d = date.splitn(3, '-').map(|p| p.parse::<i64>().ok());
    let (y, m, day) = (d.next()??, d.next()??, d.next()??);
    let (clock, offset) = match time.find(['Z', 'z', '+', '-']) {
        Some(i) => (&time[..i], &time[i..]),
        None => (time, "Z"),
    };
    let mut c = clock.splitn(3, ':');
    let (h, min) = (
        c.next()?.parse::<i64>().ok()?,
        c.next()?.parse::<i64>().ok()?,
    );
    let sec = c.next().map_or(Some(0.), |s| s.parse::<f64>().ok())?;
    let shift = match offset.as_bytes().first() {
        Some(b'+' | b'-') => {
            let (oh, om) = offset[1..].split_once(':').unwrap_or((&offset[1..], "0"));
            let minutes = oh.parse::<i64>().ok()? * 60 + om.parse::<i64>().ok()?;
            if offset.starts_with('-') {
                -minutes
            } else {
                minutes
            }
        }
        _ => 0,
    };
    // Days since 1970 from a civil date (Howard Hinnant's algorithm).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some((days * 86_400 + h * 3600 + (min - shift) * 60) as f64 + sec)
}

// MARK: The kept readings

static KEPT: Mutex<Option<Map<String, Value>>> = Mutex::new(None);

fn file(dir: &Path) -> std::path::PathBuf {
    dir.join("usage-limits.json")
}

/// The readings kept, by `claude`, `codex` and `gemini`.
pub fn readings() -> Map<String, Value> {
    let mut kept = KEPT.lock().unwrap();
    kept.get_or_insert_with(|| {
        std::fs::read_to_string(file(&crate::settings::support_dir()))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    })
    .clone()
}

/// Keep a reading, and save it, unless it says nothing.
pub fn record(kind: Kind, reading: &Reading) {
    if !reading.any() {
        return;
    }
    let mut all = readings();
    all.insert(kind.key().into(), json!(reading));
    if !cfg!(test) {
        let dir = crate::settings::support_dir();
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(file(&dir), Value::Object(all.clone()).to_string());
    }
    *KEPT.lock().unwrap() = Some(all);
}

/// Each time Claude Code answers in EditR, keep the limits it reported.
pub fn heard_from_claude(output: &str) {
    if let Some(reading) = claude_reading(output, now()) {
        record(Kind::Claude, &reading);
    }
}

// MARK: Asking

/// Ask Codex or Antigravity for their limits, which costs nothing.
pub async fn refresh(tool: &Tool) -> Option<Reading> {
    let reading = match tool.kind {
        Kind::Claude => return None,
        Kind::Codex => ask_codex(tool).await,
        Kind::Gemini => {
            let mut command = tool.command();
            command
                .args(["usage", "--json"])
                .stdin(Stdio::null())
                .stderr(Stdio::null());
            let out = tokio::time::timeout(Duration::from_secs(30), command.output())
                .await
                .ok()?
                .ok()?;
            antigravity_reading(&String::from_utf8_lossy(&out.stdout), now())
        }
    }?;
    record(tool.kind, &reading);
    Some(reading)
}

/// Codex's app server, started for one `account/rateLimits/read` request and then stopped.
async fn ask_codex(tool: &Tool) -> Option<Reading> {
    let mut command = tool.command();
    command
        .arg("app-server")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = command.spawn().ok()?;
    let mut input = child.stdin.take()?;
    let lines = [
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"clientInfo":{"name":"editr","title":"EditR","version":"1"}}}"#,
        r#"{"jsonrpc":"2.0","method":"initialized"}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"account/rateLimits/read"}"#,
    ];
    input
        .write_all((lines.join("\n") + "\n").as_bytes())
        .await
        .ok()?;
    let mut output = BufReader::new(child.stdout.take()?).lines();
    let read = async {
        while let Ok(Some(line)) = output.next_line().await {
            if let Some(reading) = codex_reading(&line, now()) {
                return Some(reading);
            }
            if serde_json::from_str::<Value>(&line)
                .is_ok_and(|e| number(&e["id"]) == Some(2.) && !e["error"].is_null())
            {
                return None;
            }
        }
        None
    };
    let reading = tokio::time::timeout(Duration::from_secs(15), read)
        .await
        .ok()
        .flatten();
    let _ = child.kill().await;
    reading
}

/// Ask Claude Code's smallest model to say "ok", which uses a sliver of the limit, to read the
/// latest figures.
pub async fn check_claude(tool: &Tool) -> Result<Reading, String> {
    let folder = std::env::temp_dir();
    let args: Vec<String> = [
        "-p",
        "--tools",
        "",
        "--no-session-persistence",
        "--model",
        "haiku",
        "--output-format",
        "stream-json",
        "--verbose",
        "--",
        "Reply with just: ok",
    ]
    .map(str::to_owned)
    .to_vec();
    let output = super::tools::run(tool, &args, None, &folder, 60).await?;
    if let Some((_, _, ids)) = super::claude_models::reply(&output) {
        super::claude_models::learn(&ids);
    }
    let reading = claude_reading(&output, now())
        .ok_or("Claude Code didn't report its limits. An API key has none.")?;
    record(Kind::Claude, &reading);
    Ok(reading)
}

// MARK: The window

fn installed() -> Vec<Tool> {
    super::tools::installed_in(&super::tools::search_dirs())
}

/// The AIs EditR runs on this PC and what each last reported.
#[tauri::command]
pub async fn usage_view() -> Value {
    let tools = tauri::async_runtime::spawn_blocking(installed)
        .await
        .unwrap_or_default();
    json!({
        "tools": tools.iter().map(|t| json!({"kind": t.kind.key(), "name": t.name()})).collect::<Vec<_>>(),
        "readings": readings(),
    })
}

/// Refresh one AI's limits: Codex and Antigravity are asked for free; Claude Code answers "ok".
#[tauri::command]
pub async fn usage_refresh(kind: String) -> Result<Value, String> {
    let tools = tauri::async_runtime::spawn_blocking(installed)
        .await
        .unwrap_or_default();
    let tool = tools
        .iter()
        .find(|t| t.kind.key() == kind)
        .ok_or("That AI isn't on this PC.")?;
    match tool.kind {
        Kind::Claude => check_claude(tool).await?,
        _ => refresh(tool).await.ok_or_else(|| {
            format!(
                "{} didn't report its limits. Make sure it's signed in.",
                tool.name()
            )
        })?,
    };
    Ok(json!(readings()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claude_reports_its_windows_old_and_new() {
        let new = json!({"type":"rate_limit_event","rate_limit_info":{"unifiedWindows":{
            "five_hour":{"utilization":0.42,"resetsAt":1_800_000_000},
            "seven_day":{"utilization":"1.3","resetsAt":1_800_100_000}}}});
        let old = json!({"type":"rate_limit_event","rate_limit_info":{"rateLimitType":"five_hour","utilization":0.1}});
        let text = format!("{old}\n{{\"type\":\"result\"}}\n{new}");
        let r = claude_reading(&text, 5.).unwrap();
        assert_eq!(r.five_hour, Some(window(0.42, Some(1_800_000_000.))));
        assert_eq!(r.weekly.unwrap().used, 1.);
        assert_eq!(
            claude_reading(&old.to_string(), 5.)
                .unwrap()
                .five_hour
                .unwrap()
                .used,
            0.1
        );
        assert!(claude_reading("{\"type\":\"result\"}", 5.).is_none());
    }

    #[test]
    fn codex_and_antigravity_report_theirs() {
        let line = json!({"id":2,"result":{"rateLimits":{"planType":"Plus",
            "primary":{"usedPercent":25,"windowDurationMins":300,"resetsAt":100},
            "secondary":{"usedPercent":80,"windowDurationMins":10080}}}});
        let r = codex_reading(&line.to_string(), 1.).unwrap();
        assert_eq!(r.five_hour.unwrap().used, 0.25);
        assert_eq!(r.weekly.unwrap().used, 0.8);
        assert_eq!(r.plan.as_deref(), Some("chatgptPlus"));
        assert!(codex_reading(r#"{"id":1,"result":{}}"#, 1.).is_none());

        let agy = json!({"command":{"data":{"groups":[
            {"name":"Gemini","buckets":[{"window":"weekly","remaining_fraction":0.75,"reset_time":"2026-12-20T00:00:00Z"}]},
            {"name":"Claude","buckets":[{"name":"Weekly Remaining","window":"weekly","remaining_fraction":0.5}]}]}}});
        let r = antigravity_reading(&agy.to_string(), 1.).unwrap();
        assert_eq!(r.weekly.as_ref().unwrap().used, 0.25);
        assert!(r.weekly.unwrap().resets.is_some());
        assert_eq!(r.others["Claude · Weekly"].used, 0.5);
        assert!(antigravity_reading("not json", 1.).is_none());
    }

    #[test]
    fn rfc3339_times() {
        assert_eq!(seconds_of("1970-01-01T00:00:00Z"), Some(0.));
        assert_eq!(seconds_of("2026-12-20T00:00:00Z"), Some(1_797_724_800.));
        assert_eq!(
            seconds_of("2026-12-20T05:30:00+05:30"),
            Some(1_797_724_800.)
        );
        assert_eq!(seconds_of("2000-03-01T00:00:01.5Z"), Some(951_868_801.5));
        assert_eq!(seconds_of("soon"), None);
    }

    #[test]
    fn readings_are_kept_unless_empty() {
        record(Kind::Codex, &Reading::default());
        assert!(readings().get("codex").is_none());
        record(
            Kind::Codex,
            &Reading {
                weekly: Some(window(0.5, None)),
                seen: 1.,
                ..Default::default()
            },
        );
        assert_eq!(readings()["codex"]["weekly"]["used"], 0.5);
    }
}
