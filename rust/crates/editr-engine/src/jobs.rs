//! Stateless scheduling. The host persists a single next deadline per job,
//! coalesces file events and arms one timer across all jobs.
use anyhow::{Context, Result, ensure};
use chrono::{DateTime, Days, Local, TimeZone};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
struct Job {
    id: String,
    trigger: String,
    next: i64,
    hours: u32,
    #[serde(default)]
    events: Vec<i64>,
}

fn next_calendar(now: i64, first: i64, days: u64) -> Result<i64> {
    let from = DateTime::from_timestamp(first, 0)
        .context("Invalid start date")?
        .with_timezone(&Local);
    let today = DateTime::from_timestamp(now, 0)
        .context("Invalid date")?
        .with_timezone(&Local);
    let passed = (today.date_naive() - from.date_naive()).num_days().max(0) as u64;
    let mut add = passed / days * days;
    for _ in 0..3 {
        let date = from
            .date_naive()
            .checked_add_days(Days::new(add))
            .context("Date overflow")?;
        // In a spring-forward gap choose the first valid minute after the intended time.
        for minute in 0..=180 {
            let Some(naive) = date
                .and_time(from.time())
                .checked_add_signed(chrono::Duration::minutes(minute))
            else {
                break;
            };
            if let Some(next) = Local.from_local_datetime(&naive).earliest() {
                if next.timestamp() > now {
                    return Ok(next.timestamp());
                }
                break;
            }
        }
        add += days;
    }
    anyhow::bail!("No valid local date")
}

pub fn plan(raw: &str) -> Result<Value> {
    let input: Value = serde_json::from_str(raw)?;
    let now = input["now"].as_i64().context("Missing time")?;
    let jobs: Vec<Job> = serde_json::from_value(input["jobs"].clone())?;
    ensure!(
        (0..=253402300799).contains(&now) && jobs.len() <= 128,
        "Invalid job schedule"
    );
    let mut result = Vec::new();
    for job in jobs {
        ensure!(
            job.next >= 0
                && job.next <= 253402300799
                && job.id.len() <= 128
                && (1..=8760).contains(&job.hours),
            "Invalid job"
        );
        let (due, next) = match job.trigger.as_str() {
            "folder" | "memory" | "phone" => {
                let deadline = job
                    .events
                    .iter()
                    .copied()
                    .max()
                    .filter(|t| *t >= 0 && *t <= now)
                    .map(|event| event + if job.trigger == "phone" { 0 } else { 2 });
                (
                    deadline.is_some_and(|d| d <= now),
                    deadline.filter(|d| *d > now),
                )
            }
            "daily" | "weekly" | "interval" => {
                if job.next > now {
                    (false, Some(job.next))
                } else {
                    let next = if job.trigger == "interval" {
                        let seconds = job.hours as i64 * 3600;
                        job.next + ((now - job.next) / seconds + 1) * seconds
                    } else {
                        next_calendar(now, job.next, if job.trigger == "weekly" { 7 } else { 1 })?
                    };
                    (true, Some(next))
                }
            }
            _ => anyhow::bail!("Unknown trigger"),
        };
        result.push(json!({"id":job.id,"due":due,"next":next}));
    }
    Ok(json!(result))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missed_slots_coalesce() {
        let call = |trigger: &str, now: i64| {
            plan(&json!({"now":now,"jobs":[{"id":"a","hours":2,"trigger":trigger,"next":100,"events":[100,100,101,102]}]}).to_string()).unwrap()[0].clone()
        };
        assert_eq!(call("interval", 99)["due"], false);
        assert_eq!(call("interval", 100)["next"], 7300);
        assert_eq!(call("interval", 21702)["next"], 28900);
        for name in ["daily", "weekly"] {
            let row = call(name, 1700000000);
            assert_eq!(row["due"], true);
            assert!(row["next"].as_i64().unwrap() > 1700000000);
        }
        assert_eq!(call("folder", 103)["next"], 104);
        assert_eq!(call("folder", 104)["due"], true);
        assert_eq!(call("memory", 104)["next"], Value::Null);
        assert_eq!(call("phone", 102)["due"], true);
    }
}
