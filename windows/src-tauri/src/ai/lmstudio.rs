//! LM Studio's local server, reached on this PC only (127.0.0.1:1234), as on the Mac. A small
//! HTTP/1.1 client is enough for its two calls, so nothing else is needed for it.
use serde_json::{Value, json};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

pub const ADDRESS: &str = "127.0.0.1:1234";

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
    let body = json!({
        "model": model,
        "messages": [{"role": "system", "content": system}, {"role": "user", "content": user}],
        "max_tokens": 300,
        "temperature": 0.7,
    });
    let failed = || "LM Studio did not answer. Check that its local server is running.".to_owned();
    let (status, body) = tokio::time::timeout(
        Duration::from_secs(90),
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

async fn request(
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
