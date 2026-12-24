//! Local model servers, reached on this PC only: LM Studio's (127.0.0.1:1234), as on the Mac, and
//! Ollama's (127.0.0.1:11434) beside it. Both speak the same OpenAI-style API, so a small HTTP/1.1
//! client handles chat. LM Studio also has a native inventory in studio.rs. Ollama's models carry the prefix `ollama:` everywhere
//! EditR keeps a model, so one kind of member covers both servers. EditR's own Phi-4-mini joins
//! them as `editr:phi-4-mini` once it's downloaded, answered on this PC without any server.
use serde_json::{Value, json};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

pub const ADDRESS: &str = "127.0.0.1:1234";
pub const OLLAMA: &str = "127.0.0.1:11434";
const OLLAMA_PREFIX: &str = "ollama:";
/// EditR's on-device model, wherever a local model can be chosen.
pub const PHI: &str = "editr:phi-4-mini";

/// Where the local servers listen: LM Studio's, then Ollama's (tests use others).
#[derive(Clone, Debug, PartialEq)]
pub struct Servers {
    pub lm_studio: String,
    pub ollama: String,
}

impl Default for Servers {
    fn default() -> Self {
        Servers {
            lm_studio: ADDRESS.into(),
            ollama: OLLAMA.into(),
        }
    }
}

/// Whether a model is one of Ollama's rather than LM Studio's.
pub fn is_ollama(model: &str) -> bool {
    model.starts_with(OLLAMA_PREFIX)
}

/// Which app serves a model, as the window names it.
pub fn server_name(model: &str) -> &'static str {
    if model == PHI {
        "EditR"
    } else if is_ollama(model) {
        "Ollama"
    } else {
        "LM Studio"
    }
}

/// A model's short name: LM Studio's without its publisher, Ollama's without `:latest`.
pub fn short_name(model: &str) -> String {
    if model == PHI {
        return crate::local::NAME.into();
    }
    let name = match model.strip_prefix(OLLAMA_PREFIX) {
        Some(ollama) => ollama.strip_suffix(":latest").unwrap_or(ollama),
        None => model.rsplit('/').next().unwrap_or(model),
    };
    name.chars().take(28).collect()
}

/// The local models: Phi-4-mini when downloaded, then LM Studio's and Ollama's; none from a server
/// that's off.
pub async fn all_models(servers: &Servers) -> Vec<String> {
    let (lm, ollama) = tokio::join!(
        super::studio::keys(&servers.lm_studio),
        models(&servers.ollama)
    );
    crate::local::available()
        .then(|| PHI.to_owned())
        .into_iter()
        .chain(lm)
        .chain(ollama.into_iter().map(|m| format!("{OLLAMA_PREFIX}{m}")))
        .collect()
}

/// How long a reply may be, in tokens, and how many seconds to wait for it.
#[derive(Clone, Copy)]
pub struct Length {
    pub tokens: u32,
    pub seconds: u64,
}
/// A chat's short reply.
const SHORT: Length = Length {
    tokens: 300,
    seconds: 90,
};

/// One reply from a local model, from whichever server has it.
pub async fn reply(
    servers: &Servers,
    model: &str,
    system: &str,
    user: &str,
) -> Result<String, String> {
    reply_within(servers, model, system, user, SHORT).await
}

/// `reply`, as long as `length` allows.
pub async fn reply_within(
    servers: &Servers,
    model: &str,
    system: &str,
    user: &str,
    length: Length,
) -> Result<String, String> {
    if model == PHI {
        let (system, user) = (system.to_owned(), user.to_owned());
        return tokio::task::spawn_blocking(move || {
            use crate::local::Brain;
            crate::local::shared().say(&system, &user, 1500)
        })
        .await
        .map_err(|e| e.to_string())?;
    }
    match model.strip_prefix(OLLAMA_PREFIX) {
        Some(name) => chat_within(&servers.ollama, name, system, user, length)
            .await
            .map_err(|_| "Ollama did not answer. Check that it's running.".to_owned()),
        None => super::studio::reply(&servers.lm_studio, model, system, user, length).await,
    }
}

/// The models LM Studio serves, without embedding models; none when its server is off.
pub async fn models(address: &str) -> Vec<String> {
    let Ok(Ok((200, body))) = tokio::time::timeout(
        Duration::from_secs(2),
        request(address, "GET", "/v1/models", None),
    )
    .await
    else {
        return Vec::new();
    };
    serde_json::from_slice::<Value>(&body)
        .ok()
        .and_then(|v| v["data"].as_array().cloned())
        .into_iter()
        .flatten()
        .filter_map(|m| m["id"].as_str().map(String::from))
        .filter(|id| !id.to_lowercase().contains("embed"))
        .collect()
}

/// One reply from a model, with a system prompt and the user's message.
pub async fn chat(address: &str, model: &str, system: &str, user: &str) -> Result<String, String> {
    chat_within(address, model, system, user, SHORT).await
}

pub async fn chat_within(
    address: &str,
    model: &str,
    system: &str,
    user: &str,
    length: Length,
) -> Result<String, String> {
    let body = json!({
        "model": model,
        "messages": [{"role": "system", "content": system}, {"role": "user", "content": user}],
        "max_tokens": length.tokens,
        "temperature": 0.7,
    });
    let failed = || "LM Studio did not answer. Check that its local server is running.".to_owned();
    let (status, body) = tokio::time::timeout(
        Duration::from_secs(length.seconds),
        request(
            address,
            "POST",
            "/v1/chat/completions",
            Some(&body.to_string()),
        ),
    )
    .await
    .map_err(|_| failed())?
    .map_err(|_| failed())?;
    if status != 200 {
        return Err(failed());
    }
    let answer: Value = serde_json::from_slice(&body).map_err(|_| failed())?;
    Ok(answer["choices"][0]["message"]["content"]
        .as_str()
        .unwrap_or("")
        .to_owned())
}

pub(super) async fn request(
    address: &str,
    method: &str,
    path: &str,
    body: Option<&str>,
) -> std::io::Result<(u16, Vec<u8>)> {
    let mut stream = TcpStream::connect(address).await?;
    let body = body.unwrap_or("");
    let message = format!(
        "{method} {path} HTTP/1.1\r\nHost: {address}\r\nAccept: application/json\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(message.as_bytes()).await?;
    let mut raw = Vec::new();
    stream.take(32 * 1024 * 1024).read_to_end(&mut raw).await?;
    parse(&raw).ok_or_else(|| std::io::Error::other("unreadable reply"))
}

/// The status and body of an HTTP/1.1 reply, with a chunked body put back together.
fn parse(raw: &[u8]) -> Option<(u16, Vec<u8>)> {
    let end = raw.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = std::str::from_utf8(&raw[..end]).ok()?;
    let status = head.split_whitespace().nth(1)?.parse().ok()?;
    let body = &raw[end + 4..];
    let chunked = head.lines().any(|l| {
        let l = l.to_ascii_lowercase();
        l.starts_with("transfer-encoding:") && l.contains("chunked")
    });
    if !chunked {
        return Some((status, body.to_vec()));
    }
    let mut out = Vec::new();
    let mut rest = body;
    loop {
        let line = rest.windows(2).position(|w| w == b"\r\n")?;
        let size_text = std::str::from_utf8(&rest[..line]).ok()?;
        let size = usize::from_str_radix(size_text.split(';').next()?.trim(), 16).ok()?;
        rest = &rest[line + 2..];
        if size == 0 {
            return Some((status, out));
        }
        out.extend_from_slice(rest.get(..size)?);
        rest = rest.get(size + 2..)?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ollama_models_are_told_apart_and_named_briefly() {
        assert!(is_ollama("ollama:llama3.2:latest"));
        assert!(!is_ollama("qwen/qwen3-8b"));
        assert_eq!(short_name("ollama:llama3.2:latest"), "llama3.2");
        assert_eq!(short_name("ollama:qwen3:8b"), "qwen3:8b");
        assert_eq!(short_name("qwen/qwen3-8b"), "qwen3-8b");
        assert_eq!(server_name("ollama:x"), "Ollama");
        assert_eq!(short_name(PHI), "Phi-4-mini");
        assert_eq!(server_name(PHI), "EditR");
        assert!(!is_ollama(PHI));
    }

    #[test]
    fn replies_are_read_plain_or_chunked() {
        assert_eq!(
            parse(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nhi"),
            Some((200, b"hi".to_vec()))
        );
        assert_eq!(
            parse(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n2\r\nde\r\n0\r\n\r\n"),
            Some((200, b"abcde".to_vec()))
        );
        assert_eq!(parse(b"garbage"), None);
    }
}
