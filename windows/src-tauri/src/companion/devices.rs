//! Paired phones and computers (`Companion\devices.json`) and linked computers
//! (`Companion\links.json`), in the Mac's file format so the two read each other's lists.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// A phone or computer paired with this one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub model: String,
    /// SHA-256 of the device's TLS certificate.
    pub fingerprint: String,
    /// The device's answer key (an uncompressed P-256 point, base64). Every Allow or Deny from a
    /// phone is signed with it.
    pub answer_key: String,
    /// When it paired, as ISO 8601.
    pub paired: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_seen: Option<String>,
    /// read, suggest or full.
    #[serde(default = "suggest")]
    pub changes: String,
    /// Approve or reject Review Queue changes from the phone.
    #[serde(default)]
    pub approve: bool,
    /// off, read or post.
    #[serde(default = "post")]
    pub chat: String,
    #[serde(default = "off")]
    pub computer: String,
    /// off, see or answer.
    #[serde(default = "answer")]
    pub requests: String,
    /// "mac" for another computer (a Mac or a PC); none for a phone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
}

fn suggest() -> String {
    "suggest".into()
}
fn post() -> String {
    "post".into()
}
fn answer() -> String {
    "answer".into()
}

fn off() -> String {
    "off".into()
}
impl Device {
    pub fn access(&self) -> &'static str {
        match self.computer.as_str() {
            "control" if !self.is_computer() && self.chat == "post" => "control",
            "watch" if !self.is_computer() => "watch",
            _ => "off",
        }
    }
    pub fn is_computer(&self) -> bool {
        self.kind.as_deref() == Some("mac")
    }
    pub fn client(&self) -> String {
        format!("device:{}", self.id)
    }
}

/// Another computer this one connected to.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Link {
    /// The id the other computer gave this one when pairing.
    pub id: String,
    pub name: String,
    /// SHA-256 of the other computer's certificate, pinned when pairing.
    pub fingerprint: String,
    pub hosts: Vec<String>,
    pub port: u16,
    pub paired: String,
}

pub fn folder(support: &Path) -> PathBuf {
    support.join("Companion")
}

pub fn load<T: for<'de> Deserialize<'de>>(support: &Path, name: &str) -> Vec<T> {
    std::fs::read(folder(support).join(name))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// Save a list with sorted keys, as the Mac does, through a temporary file.
pub fn save<T: Serialize>(support: &Path, name: &str, items: &[T]) -> Result<(), String> {
    let dir = folder(support);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // serde_json's maps are sorted, so going through a Value sorts the keys.
    let value = serde_json::to_value(items).map_err(|e| e.to_string())?;
    let bytes = serde_json::to_vec_pretty(&value).map_err(|e| e.to_string())?;
    let file = dir.join(name);
    let temporary = dir.join(format!("{name}.new"));
    std::fs::write(&temporary, bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&temporary, &file).map_err(|e| e.to_string())
}

/// What a device may see of its own settings.
pub fn settings(d: &Device, level: Option<&str>) -> Value {
    json!({
        "id": d.id, "name": d.name, "changes": d.changes, "approve": d.approve,
        "chat": d.chat, "computer":d.access(), "requests": d.requests, "level": level.unwrap_or("personal"),
    })
}

/// Now, as ISO 8601 in UTC without fractions, as Swift's `.iso8601` writes it.
pub fn now() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    iso8601(seconds)
}

pub fn iso8601(seconds: i64) -> String {
    let days = seconds.div_euclid(86_400);
    let rest = seconds.rem_euclid(86_400);
    // Howard Hinnant's civil-from-days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

/// A random UUID (version 4) in lowercase, as the Mac's ids.
pub fn uuid() -> String {
    let mut b = [0u8; 16];
    let _ = ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut b);
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h = super::identity::hex(&b);
    format!(
        "{}-{}-{}-{}-{}",
        &h[..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..]
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_and_ids_look_like_the_macs() {
        assert_eq!(iso8601(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso8601(1_796_391_000), "2026-12-04T13:30:00Z");
        assert_eq!(iso8601(951_782_400), "2000-02-29T00:00:00Z");
        let id = uuid();
        assert_eq!(id.len(), 36);
        assert_eq!(&id[14..15], "4");
        assert_ne!(id, uuid());
    }

    #[test]
    fn the_device_list_reads_the_macs_format() {
        // A list as the Mac writes it: sorted keys, ISO dates, no kind for a phone.
        let mac = r#"[{"answerKey":"BAAA","approve":false,"changes":"suggest","chat":"post",
            "fingerprint":"ab","id":"1","lastSeen":"2026-12-01T10:00:00Z","model":"Pixel 8",
            "name":"Pixel","paired":"2026-11-30T09:00:00Z","requests":"answer"}]"#;
        let dir = tempfile::TempDir::new().unwrap();
        std::fs::create_dir_all(folder(dir.path())).unwrap();
        std::fs::write(folder(dir.path()).join("devices.json"), mac).unwrap();
        let mut devices: Vec<Device> = load(dir.path(), "devices.json");
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0].access(), "off");
        assert!(!devices[0].is_computer());
        assert_eq!(devices[0].client(), "device:1");
        devices[0].kind = Some("mac".into());
        save(dir.path(), "devices.json", &devices).unwrap();
        let text = std::fs::read_to_string(folder(dir.path()).join("devices.json")).unwrap();
        assert!(text.find("\"answerKey\"").unwrap() < text.find("\"kind\"").unwrap());
        let again: Vec<Device> = load(dir.path(), "devices.json");
        assert_eq!(again, devices);
        assert_eq!(settings(&again[0], None)["level"], "personal");
    }
}
