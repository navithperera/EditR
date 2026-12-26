//! Questions from connected apps to the AIs EditR runs: `ask_models` and `ask_ai`.
//!
//! The app holds each question, asks the owner first and runs the AI; this process passes one
//! request to it over a local port and returns. Nothing here is written to disk or logged. The
//! port is open only while the owner has "Let connected apps ask your AIs" on.
//!
//! Requests: `{"action": "models"}` → `{"limit", "models"}`, and `{"action": "ask", "id",
//! "sender", "model", "message"}` → `{"state"}`, with the answer once it is done. The same ID asks
//! how that question is going and never asks the AI again.
use anyhow::{Result, ensure};
use editr_channel::{ASK_MESSAGE, ASK_PORT};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

const CLOSED: &str = "EditR isn't taking questions from apps. Ask the owner to open EditR and turn on \
\"Let connected apps ask your AIs\" in Settings › Connected AIs.";

/// An app's name as EditR shows it to the owner: one short line of plain text.
fn sender(raw: &str) -> Result<String> {
    let name = raw.trim();
    ensure!(
        !name.is_empty() && name.chars().count() <= 40 && editr_channel::plain_name(name),
        "Give the name of the app asking, in up to 40 characters, with nothing invisible in it."
    );
    Ok(name.to_owned())
}

fn question(id: &str, from: &str, model: Option<&str>, message: &str) -> Result<Value> {
    let id =
        uuid::Uuid::parse_str(id).map_err(|_| anyhow::anyhow!("request_id must be a UUID."))?;
    ensure!(!message.trim().is_empty(), "The message is empty.");
    ensure!(
        message.len() <= ASK_MESSAGE,
        "The message is {} bytes. EditR takes up to {ASK_MESSAGE}.",
        message.len()
    );
    let model = model.map(str::trim).filter(|m| !m.is_empty());
    ensure!(
        model.is_none_or(|m| m.len() <= 300),
        "Unknown model. Call ask_models for the list."
    );
    Ok(
        json!({"action": "ask", "id": id.to_string(), "sender": sender(from)?, "model": model, "message": message}),
    )
}

fn send(payload: Value) -> Result<Value> {
    // EditR marks the AIs it runs: one that answers a question can't ask another.
    ensure!(
        std::env::var_os("EDITR_EXPLAINING").is_none(),
        "An AI that EditR is running can't ask another one."
    );
    // `EDITR_ASK_PORT` moves the port, so tests can run beside EditR.
    let port = std::env::var("EDITR_ASK_PORT").unwrap_or_else(|_| ASK_PORT.to_owned());
    crate::wavr::send_open(&port, payload, 5.0)?.ok_or_else(|| anyhow::anyhow!(CLOSED))
}

pub fn models() -> Result<Value> {
    // The Mac app answers "looking" while it finds the models here now.
    let until = Instant::now() + Duration::from_secs(15);
    loop {
        let reply = send(json!({"action": "models"}))?;
        if reply["state"] != "looking" {
            return Ok(reply);
        }
        ensure!(
            Instant::now() < until,
            "EditR is still looking for your AIs. Try again in a moment."
        );
        std::thread::sleep(Duration::from_millis(200));
    }
}

pub fn ask(id: &str, from: &str, model: Option<&str>, message: &str) -> Result<Value> {
    send(question(id, from, model, message)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    const ID: &str = "6f1c1e0a-5a43-4d0b-9a55-0d6f0c0c9f11";

    #[test]
    fn a_question_is_passed_on_whole() {
        let long = "é\n\"".repeat(6_000);
        assert_eq!(long.len(), ASK_MESSAGE);
        let q = question(ID, " Spectralyzer ", Some("claude:opus"), &long).unwrap();
        assert_eq!(q["message"].as_str(), Some(long.as_str()));
        assert_eq!(q["sender"], "Spectralyzer");
        assert_eq!(q["model"], "claude:opus");
        let bytes = serde_json::to_vec(&q).unwrap().len();
        assert!(bytes <= editr_channel::max_request(ASK_PORT));
        // JSON writes a control character as six bytes.
        let worst = question(ID, "App", None, &"\u{1}".repeat(ASK_MESSAGE)).unwrap();
        assert!(serde_json::to_vec(&worst).unwrap().len() <= editr_channel::max_request(ASK_PORT));
    }

    #[test]
    fn bad_questions_are_refused_here() {
        for (id, from, message) in [
            ("bad", "App", "Hello"),
            (ID, "", "Hello"),
            (ID, "Two\nlines", "Hello"),
            (ID, "Spectralyzer\u{200B}", "Hello"),
            (ID, &"x".repeat(41), "Hello"),
            (ID, "App", " \n"),
            (ID, "App", &"x".repeat(ASK_MESSAGE + 1)),
        ] {
            assert!(question(id, from, None, message).is_err());
        }
        assert_eq!(
            question(ID, "App", Some(" "), "Hello").unwrap()["model"],
            Value::Null
        );
    }
}
