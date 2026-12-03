//! Other computers this PC connected to (Macs or PCs running EditR): pairing with one, reading
//! its memories, and letting AIs on this PC read them too. The Windows port of
//! `macos/EditR/App/MacLinks.swift`.
//!
//! A connection is TLS 1.3 with this PC's own key, trusting only the other computer's pinned key
//! (or, while pairing, recording the key it shows), and numbered JSON requests over a WebSocket,
//! as phones use. Notes read from another computer stay in memory; nothing is written to disk
//! until the owner adds or replaces memories here.
use super::devices::{self, Link};
use super::{Inner, Notice, PORT, dnssd, identity};
use futures_util::{SinkExt, StreamExt};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{DigitallySignedStruct, SignatureScheme};
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;

/// The pipe `editr-engine mcp` asks (see `linked.rs`), open only while a computer is shared.
pub const PIPE: &str = "com.editr.linked";
const LOST: &str = "Lost the connection to the other computer.";

pub(crate) struct Links {
    support: PathBuf,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    links: Vec<Link>,
    online: BTreeSet<String>,
    connections: HashMap<String, Arc<Connection>>,
    /// The linked computer whose memories AIs connected to this PC may read.
    sharing: Option<String>,
    pipe: Option<editr_channel::Server>,
    tickets: HashMap<String, Ticket>,
    browser: Option<dnssd::Browser>,
    /// The number both computers show while pairing.
    number: Option<String>,
}

enum Ticket {
    Pending,
    Done(Value),
    Failed(String),
}

impl Links {
    pub(crate) fn load(support: &Path) -> Links {
        Links {
            support: support.to_path_buf(),
            state: Mutex::new(State {
                links: devices::load(support, "links.json"),
                ..State::default()
            }),
        }
    }

    fn save(&self, links: &[Link]) {
        let _ = devices::save(&self.support, "links.json", links);
    }

    pub(crate) fn list(&self) -> Vec<Link> {
        self.state.lock().unwrap().links.clone()
    }

    fn find(&self, id: &str) -> Result<Link, String> {
        self.list()
            .into_iter()
            .find(|l| l.id == id)
            .ok_or_else(|| "That computer isn't linked any more.".to_string())
    }

    /// What Settings › Devices and the Other Computer screen show.
    pub(crate) fn status(&self, me: &str) -> Value {
        let state = self.state.lock().unwrap();
        let links: Vec<Value> = state
            .links
            .iter()
            .map(|l| {
                let mut v = serde_json::to_value(l).unwrap_or_default();
                v["online"] = json!(state.online.contains(&l.id));
                v
            })
            .collect();
        let nearby = if state.browser.is_some() {
            dnssd::found(me)
        } else {
            Vec::new()
        };
        json!({
            "links": links,
            "sharing": state.sharing,
            "nearby": nearby,
            "number": state.number,
        })
    }

    /// Look for other computers on this network (while the Connect sheet is open).
    pub(crate) fn browse(&self, on: bool) {
        let mut state = self.state.lock().unwrap();
        if !on {
            state.browser = None;
        } else if state.browser.is_none() {
            state.browser = dnssd::browse();
        }
    }

    // MARK: Pairing

    /// Pair with the computer at `host`, using its 8-digit code. The number both computers show
    /// appears in the status; this returns once the other computer's owner confirms it.
    pub(crate) async fn pair(
        &self,
        inner: &Arc<Inner>,
        host: &str,
        name: Option<&str>,
        code: &str,
    ) -> Result<Link, String> {
        let identity = inner.identity()?;
        let (host, port) = split_host_port(host.trim());
        let host = host.as_str();
        let connection = Connection::open(inner, host, port, None, 8)
            .await
            .map_err(|(e, _)| e)?;
        let theirs = connection.seen.clone();
        if theirs.is_empty() {
            connection.close();
            return Err("The other computer showed no key.".into());
        }
        self.state.lock().unwrap().number =
            Some(identity::pairing_number(&theirs, &identity.fingerprint));
        (inner.notify)(Notice::Changed);
        let code: String = code.chars().filter(char::is_ascii_digit).collect();
        let result = connection
            .call(
                "pair",
                json!({
                    "code": code, "name": inner.name(), "model": "PC", "kind": "mac", "os": "windows",
                    "answerKey": identity.public_key(),
                }),
                300,
            )
            .await;
        connection.close();
        self.state.lock().unwrap().number = None;
        (inner.notify)(Notice::Changed);
        let result = result?;
        let mut hosts = vec![host.to_string()];
        if let Some(name) = name {
            let local = format!("{}.local", name.replace(' ', "-").replace('’', ""));
            if !hosts.contains(&local) {
                hosts.push(local);
            }
        }
        let link = Link {
            id: result["device"]["id"]
                .as_str()
                .map(str::to_string)
                .unwrap_or_else(devices::uuid),
            name: result["mac"].as_str().or(name).unwrap_or(host).to_string(),
            fingerprint: theirs.clone(),
            hosts: hosts.into_iter().filter(|h| !h.is_empty()).collect(),
            port,
            paired: devices::now(),
        };
        let mut state = self.state.lock().unwrap();
        state.links.retain(|l| l.fingerprint != theirs);
        state.links.push(link.clone());
        self.save(&state.links);
        drop(state);
        (inner.notify)(Notice::Changed);
        Ok(link)
    }

    pub(crate) fn forget(&self, inner: &Arc<Inner>, id: &str) {
        self.share(inner, None, Some(id));
        let mut state = self.state.lock().unwrap();
        if let Some(c) = state.connections.remove(id) {
            c.close();
        }
        state.online.remove(id);
        state.links.retain(|l| l.id != id);
        self.save(&state.links);
        drop(state);
        (inner.notify)(Notice::Changed);
    }

    // MARK: Talking to a linked computer

    /// A connection to a linked computer, opened on first use and reused. Tries each known
    /// address, and learns new ones (such as Tailscale's) from the other computer.
    async fn connection(&self, inner: &Arc<Inner>, link: &Link) -> Result<Arc<Connection>, String> {
        if let Some(c) = self.state.lock().unwrap().connections.get(&link.id)
            && !c.closed.load(Ordering::SeqCst)
        {
            return Ok(c.clone());
        }
        let mut last = format!("Can't reach {}.", link.name);
        for host in &link.hosts {
            match Connection::open(inner, host, link.port, Some(&link.fingerprint), 6).await {
                Ok(c) => {
                    let id = link.id.clone();
                    let weak = Arc::downgrade(inner);
                    *c.on_close.lock().unwrap() = Some(Box::new(move || {
                        if let Some(inner) = weak.upgrade() {
                            inner.links.dropped(&id);
                            (inner.notify)(Notice::Changed);
                        }
                    }));
                    {
                        let mut state = self.state.lock().unwrap();
                        state.connections.insert(link.id.clone(), c.clone());
                        state.online.insert(link.id.clone());
                    }
                    (inner.notify)(Notice::Changed);
                    if let Ok(hello) = c.call("hello", json!({"name": inner.name()}), 20).await {
                        let addresses: Vec<String> = hello["addresses"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(|a| a.as_str().map(str::to_string))
                            .collect();
                        let mut state = self.state.lock().unwrap();
                        if let Some(l) = state.links.iter_mut().find(|l| l.id == link.id) {
                            let before = l.hosts.len();
                            for a in addresses {
                                if !l.hosts.contains(&a) {
                                    l.hosts.push(a);
                                }
                            }
                            if l.hosts.len() != before {
                                let links = state.links.clone();
                                self.save(&links);
                            }
                        }
                    }
                    return Ok(c);
                }
                Err((error, seen)) => {
                    last = if seen.is_empty() || seen == link.fingerprint {
                        error
                    } else {
                        format!(
                            "Something at {host} answered with a different key than {}. EditR didn't connect.",
                            link.name
                        )
                    };
                }
            }
        }
        Err(last)
    }

    fn dropped(&self, id: &str) {
        let mut state = self.state.lock().unwrap();
        state.connections.remove(id);
        state.online.remove(id);
    }

    /// One request to a linked computer, reconnecting once if the connection dropped.
    pub(crate) async fn call(
        &self,
        inner: &Arc<Inner>,
        id: &str,
        method: &str,
        params: Value,
        seconds: u64,
    ) -> Result<Value, String> {
        let link = self.find(id)?;
        match self
            .connection(inner, &link)
            .await?
            .call(method, params.clone(), seconds)
            .await
        {
            Err(e) if e == LOST => {
                self.dropped(id);
                self.connection(inner, &link)
                    .await?
                    .call(method, params, seconds)
                    .await
            }
            other => other,
        }
    }

    /// Every note the other computer shares with this one, read into memory: never written to disk.
    pub(crate) async fn all_notes(
        &self,
        inner: &Arc<Inner>,
        id: &str,
        cap: Option<&str>,
    ) -> Result<Vec<Value>, String> {
        let with_cap = |mut v: Value| {
            if let Some(cap) = cap {
                v["cap"] = json!(cap);
            }
            v
        };
        let snapshot = self
            .call(inner, id, "snapshot", with_cap(json!({})), 60)
            .await?;
        let paths: Vec<Value> = snapshot["notes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|n| n["path"].as_str().map(|p| json!(p)))
            .collect();
        let mut notes = Vec::new();
        for chunk in paths.chunks(50) {
            let batch = self
                .call(
                    inner,
                    id,
                    "notes.batch",
                    with_cap(json!({"paths": chunk})),
                    120,
                )
                .await?;
            for note in batch.as_array().into_iter().flatten() {
                if let (Some(path), Some(raw)) = (note["path"].as_str(), note["raw"].as_str()) {
                    notes.push(json!({"path": path, "raw": raw}));
                }
            }
        }
        Ok(notes)
    }

    // MARK: AIs on this PC

    /// Share a linked computer's memories with AIs here, or stop (`closing`: only if that
    /// computer is the one shared).
    pub(crate) fn share(&self, inner: &Arc<Inner>, id: Option<&str>, closing: Option<&str>) {
        let mut state = self.state.lock().unwrap();
        match closing {
            Some(closing) => {
                if state.sharing.as_deref() == Some(closing) {
                    state.sharing = None;
                }
            }
            None => state.sharing = id.map(str::to_string),
        }
        if state.sharing.is_none() {
            state.pipe = None;
            state.tickets.clear();
        } else if state.pipe.is_none() {
            let weak = Arc::downgrade(inner);
            let handler: Arc<editr_channel::Handler> =
                Arc::new(move |bytes: &[u8]| receive(&weak, bytes));
            state.pipe = editr_channel::Server::open(PIPE, handler).ok();
        }
    }
}

/// One request from an AI's `editr-engine mcp`: start a read on the shared computer, or ask
/// whether it's done. Reads only; the other computer answers at the AI's level here, or lower.
fn receive(inner: &Weak<Inner>, bytes: &[u8]) -> Vec<u8> {
    let reply = |v: Value| v.to_string().into_bytes();
    let Some(inner) = inner.upgrade() else {
        return reply(json!({"error": "EditR is closing."}));
    };
    let Ok(request) = serde_json::from_slice::<Value>(bytes) else {
        return reply(json!({"error": "Invalid request"}));
    };
    let links = &inner.links;
    match request["action"].as_str() {
        Some("start") => {
            let (sharing, link) = {
                let state = links.state.lock().unwrap();
                let sharing = state.sharing.clone();
                let link = sharing
                    .as_ref()
                    .and_then(|id| state.links.iter().find(|l| &l.id == id).cloned());
                (sharing, link)
            };
            let (Some(id), Some(link)) = (sharing, link) else {
                return reply(json!({"error": "No other computer is shared now."}));
            };
            let method = request["method"].as_str().unwrap_or("").to_string();
            if !["map", "search", "notes.read"].contains(&method.as_str()) {
                return reply(json!({"error": "Only reading is allowed."}));
            }
            let level = request["level"].as_str().unwrap_or("normal");
            let mut params = match &request["params"] {
                Value::Object(o) => Value::Object(
                    o.iter()
                        .filter(|(_, v)| !v.is_null())
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect(),
                ),
                _ => json!({}),
            };
            params["cap"] = json!(if ["normal", "personal", "private"].contains(&level) {
                level
            } else {
                "normal"
            });
            let ticket = devices::uuid();
            {
                let mut state = links.state.lock().unwrap();
                if state.tickets.len() > 50 {
                    state.tickets.retain(|_, t| matches!(t, Ticket::Pending));
                }
                state.tickets.insert(ticket.clone(), Ticket::Pending);
            }
            let (task_inner, task_ticket) = (inner.clone(), ticket.clone());
            inner.handle.spawn(async move {
                let result = task_inner
                    .links
                    .call(&task_inner, &id, &method, params, 25)
                    .await;
                let mut state = task_inner.links.state.lock().unwrap();
                if let Some(slot) = state.tickets.get_mut(&task_ticket) {
                    *slot = match result {
                        Ok(v) => Ticket::Done(v),
                        Err(e) => Ticket::Failed(e),
                    };
                }
            });
            reply(json!({"ticket": ticket, "device": link.name, "this": inner.name()}))
        }
        Some("poll") => {
            let ticket = request["ticket"].as_str().unwrap_or("");
            let mut state = links.state.lock().unwrap();
            match state.tickets.get(ticket) {
                Some(Ticket::Pending) => reply(json!({"pending": true})),
                Some(_) => match state.tickets.remove(ticket) {
                    Some(Ticket::Done(v)) => reply(json!({"result": v})),
                    Some(Ticket::Failed(e)) => reply(json!({"error": e})),
                    _ => reply(json!({"error": "That request ended."})),
                },
                None => reply(json!({"error": "That request ended."})),
            }
        }
        _ => reply(json!({"error": "Unknown request"})),
    }
}

// MARK: One connection

type OnClose = Arc<Mutex<Option<Box<dyn Fn() + Send + Sync>>>>;
type Waiters = Mutex<HashMap<u64, oneshot::Sender<Result<Value, String>>>>;

pub(crate) struct Connection {
    out: mpsc::UnboundedSender<Option<String>>,
    waiting: Arc<Waiters>,
    next: AtomicU64,
    closed: Arc<AtomicBool>,
    /// The key the other computer showed.
    pub seen: String,
    on_close: OnClose,
}

/// Trusts only `pin` (or anything, while pairing), and records the key it saw.
#[derive(Debug)]
struct Pin {
    pin: Option<String>,
    seen: Arc<Mutex<String>>,
    algorithms: rustls::crypto::WebPkiSupportedAlgorithms,
}

impl ServerCertVerifier for Pin {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _name: &ServerName<'_>,
        _ocsp: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let fingerprint = identity::fingerprint(end_entity);
        *self.seen.lock().unwrap() = fingerprint.clone();
        if self.pin.as_ref().is_none_or(|p| *p == fingerprint) {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(rustls::Error::InvalidCertificate(
                rustls::CertificateError::ApplicationVerificationFailure,
            ))
        }
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Err(rustls::Error::PeerIncompatible(
            rustls::PeerIncompatible::Tls13RequiredForQuic,
        ))
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.algorithms.supported_schemes()
    }
}

#[derive(Debug)]
struct OwnKey(Arc<rustls::sign::CertifiedKey>);

impl rustls::client::ResolvesClientCert for OwnKey {
    fn resolve(
        &self,
        _hints: &[&[u8]],
        schemes: &[SignatureScheme],
    ) -> Option<Arc<rustls::sign::CertifiedKey>> {
        schemes
            .contains(&SignatureScheme::ECDSA_NISTP256_SHA256)
            .then(|| self.0.clone())
    }
    fn has_certs(&self) -> bool {
        true
    }
}

impl Connection {
    /// Connect, or fail after `seconds` with the error and the key the other side showed.
    pub(crate) async fn open(
        inner: &Arc<Inner>,
        host: &str,
        port: u16,
        pin: Option<&str>,
        seconds: u64,
    ) -> Result<Arc<Connection>, (String, String)> {
        let identity = inner.identity().map_err(|e| (e, String::new()))?;
        let seen = Arc::new(Mutex::new(String::new()));
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let algorithms = provider.signature_verification_algorithms;
        let config = rustls::ClientConfig::builder_with_provider(provider)
            .with_protocol_versions(&[&rustls::version::TLS13])
            .map_err(|e| (e.to_string(), String::new()))?
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(Pin {
                pin: pin.map(str::to_string),
                seen: seen.clone(),
                algorithms,
            }))
            .with_client_cert_resolver(Arc::new(OwnKey(identity.certified())));
        let connector = tokio_rustls::TlsConnector::from(Arc::new(config));
        let bare = host
            .trim_start_matches('[')
            .trim_end_matches(']')
            .to_string();
        let url_host = if bare.contains(':') {
            format!("[{bare}]")
        } else {
            bare.clone()
        };
        let attempt = async {
            let tcp = tokio::net::TcpStream::connect((bare.as_str(), port))
                .await
                .map_err(|e| e.to_string())?;
            let _ = tcp.set_nodelay(true);
            // The other computer is known by its key, not a name, so any name will do here.
            let name = ServerName::try_from("editr").map_err(|e| e.to_string())?;
            let tls = connector
                .connect(name, tcp)
                .await
                .map_err(|e| e.to_string())?;
            let config = WebSocketConfig::default()
                .max_message_size(Some(16 << 20))
                .max_frame_size(Some(16 << 20));
            tokio_tungstenite::client_async_with_config(
                format!("wss://{url_host}:{port}/"),
                tls,
                Some(config),
            )
            .await
            .map(|(ws, _)| ws)
            .map_err(|e| e.to_string())
        };
        let ws = match tokio::time::timeout(Duration::from_secs(seconds), attempt).await {
            Ok(Ok(ws)) => ws,
            Ok(Err(e)) => {
                let seen = seen.lock().unwrap().clone();
                return Err((format!("Couldn't reach EditR at {host}. {e}"), seen));
            }
            Err(_) => {
                let seen = seen.lock().unwrap().clone();
                return Err(("The other computer didn't answer.".into(), seen));
            }
        };
        let (out, mut outgoing) = mpsc::unbounded_channel::<Option<String>>();
        let connection = Arc::new(Connection {
            out,
            waiting: Arc::new(Mutex::new(HashMap::new())),
            next: AtomicU64::new(1),
            closed: Arc::new(AtomicBool::new(false)),
            seen: seen.lock().unwrap().clone(),
            on_close: Arc::new(Mutex::new(None)),
        });
        let (waiting, closed, on_close) = (
            connection.waiting.clone(),
            connection.closed.clone(),
            connection.on_close.clone(),
        );
        inner.handle.spawn(async move {
            let mut ws = ws;
            loop {
                tokio::select! {
                    message = ws.next() => match message {
                        Some(Ok(Message::Text(text))) => answered(&waiting, text.as_str()),
                        Some(Ok(Message::Ping(_))) => { let _ = ws.flush().await; }
                        Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
                        Some(Ok(_)) => {}
                    },
                    out = outgoing.recv() => match out {
                        Some(Some(text)) => {
                            if ws.send(Message::text(text)).await.is_err() {
                                break;
                            }
                        }
                        Some(None) | None => {
                            let _ = ws.close(None).await;
                            break;
                        }
                    },
                }
            }
            closed.store(true, Ordering::SeqCst);
            for (_, w) in waiting.lock().unwrap().drain() {
                let _ = w.send(Err(LOST.into()));
            }
            if let Some(f) = on_close.lock().unwrap().take() {
                f();
            }
        });
        Ok(connection)
    }

    pub(crate) fn close(&self) {
        let _ = self.out.send(None);
    }

    /// One request; the other computer's answer, or its error.
    pub(crate) async fn call(
        &self,
        method: &str,
        params: Value,
        seconds: u64,
    ) -> Result<Value, String> {
        if self.closed.load(Ordering::SeqCst) {
            return Err(LOST.into());
        }
        let id = self.next.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = oneshot::channel();
        self.waiting.lock().unwrap().insert(id, tx);
        let body = json!({"id": id, "method": method, "params": params}).to_string();
        if self.out.send(Some(body)).is_err() {
            self.waiting.lock().unwrap().remove(&id);
            return Err(LOST.into());
        }
        match tokio::time::timeout(Duration::from_secs(seconds), rx).await {
            Ok(Ok(result)) => result,
            Ok(Err(_)) => Err(LOST.into()),
            Err(_) => {
                self.waiting.lock().unwrap().remove(&id);
                Err("The other computer took too long to answer.".into())
            }
        }
    }
}

/// "host", "host:port", "[v6]:port" or a bare IPv6 address, with EditR's port by default.
fn split_host_port(text: &str) -> (String, u16) {
    if let Some(rest) = text.strip_prefix('[')
        && let Some((host, tail)) = rest.split_once(']')
    {
        let port = tail
            .strip_prefix(':')
            .and_then(|p| p.parse().ok())
            .unwrap_or(PORT);
        return (host.to_string(), port);
    }
    match text.rsplit_once(':') {
        Some((host, port)) if !host.contains(':') => match port.parse() {
            Ok(port) => (host.to_string(), port),
            Err(_) => (text.to_string(), PORT),
        },
        _ => (text.to_string(), PORT),
    }
}

fn answered(waiting: &Waiters, text: &str) {
    let Ok(message) = serde_json::from_str::<Value>(text) else {
        return;
    };
    if message.get("event").is_some() {
        return;
    }
    let Some(id) = message["id"].as_u64() else {
        return;
    };
    if let Some(w) = waiting.lock().unwrap().remove(&id) {
        let _ = w.send(match message["error"].as_str() {
            Some(e) => Err(e.to_string()),
            None => Ok(message.get("result").cloned().unwrap_or(Value::Null)),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_addresses_may_carry_a_port() {
        assert_eq!(split_host_port("192.168.1.5"), ("192.168.1.5".into(), PORT));
        assert_eq!(
            split_host_port("studio.local:5000"),
            ("studio.local".into(), 5000)
        );
        assert_eq!(split_host_port("fe80::1"), ("fe80::1".into(), PORT));
        assert_eq!(split_host_port("[fe80::1]:5000"), ("fe80::1".into(), 5000));
    }
}
