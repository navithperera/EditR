//! Choose among the host's candidates. The host owns profiles, credentials and health.
use anyhow::{Result, ensure};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
struct Request {
    candidates: Vec<Candidate>,
    offline: bool,
    bytes: usize,
    attachments: usize,
    #[serde(default)]
    preference: String,
}
#[derive(Deserialize)]
struct Candidate {
    installed: bool,
    signed_in: bool,
    limited: bool,
    failing: bool,
    local: bool,
    // A caller can supply the order for each profile, without persisting profiles here.
    #[serde(default)]
    rank: Option<[u16; 3]>,
    #[serde(default)]
    cost: u8,
    #[serde(default)]
    latency: u8,
}
pub fn choose(raw: &str) -> Result<Value> {
    let Request {
        candidates,
        offline,
        bytes,
        attachments,
        preference,
    } = serde_json::from_str(raw)?;
    ensure!(candidates.len() <= 128, "Too many candidates");
    let level = if bytes > 1200 || attachments > 2 {
        2
    } else if bytes > 180 || attachments > 0 {
        1
    } else {
        0
    };
    let target = candidates.len().saturating_sub(1) * level;
    let winner = candidates
        .iter()
        .enumerate()
        .filter(|(_, c)| {
            c.installed && c.signed_in && !c.limited && !c.failing && (!offline || c.local)
        })
        .min_by_key(|(i, c)| {
            let bias = match preference.as_str() {
                "cost" => c.cost,
                "speed" => c.latency,
                _ => 0,
            };
            let priority = c
                .rank
                .map_or((2 * i).abs_diff(target), |order| order[level] as usize);
            (bias, priority, *i)
        })
        .map(|(i, _)| i);
    Ok(json!({"index":winner,"level":level,"offline":offline}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn routing_matrix() {
        let valid = json!({"installed":true,"signed_in":true,"limited":false,"failing":false,"local":false,"rank":[0,2,1]});
        let mut local = valid.clone();
        local["local"] = json!(true);
        local["rank"] = json!([1, 0, 2]);
        let run = |c: Value, offline: bool, bytes: usize| {
            choose(
                &json!({"candidates":c,"offline":offline,"bytes":bytes,"attachments":0})
                    .to_string(),
            )
            .unwrap()["index"]
                .clone()
        };
        assert_eq!(run(json!([valid, local]), false, 10), 0);
        assert_eq!(run(json!([valid, local]), false, 200), 1);
        assert_eq!(run(json!([valid, local]), true, 1900), 1);
        assert!(run(json!([valid]), true, 30).is_null());
        for field in ["installed", "signed_in", "limited", "failing"] {
            let mut bad = valid.clone();
            bad[field] = json!(!bad[field].as_bool().unwrap());
            assert_eq!(run(json!([bad, local]), false, 20), 1);
        }
        let mut unavailable = local.clone();
        unavailable["failing"] = json!(true);
        assert!(run(json!([valid, unavailable]), true, 200).is_null());
        assert_eq!(run(json!([unavailable, valid, valid]), false, 20), 1);
        assert_eq!(run(json!([unavailable, valid, local]), true, 20), 2);
        let mut cheap = local.clone();
        cheap["latency"] = json!(10);
        let mut fast = valid.clone();
        fast["cost"] = json!(10);
        for (pref, id) in [("cost", 0), ("speed", 1)] {
            let choice=choose(&json!({"candidates":[cheap,fast],"offline":false,"bytes":10,"attachments":0,"preference":pref}).to_string()).unwrap();
            assert_eq!(choice["index"], id);
        }
    }
}
