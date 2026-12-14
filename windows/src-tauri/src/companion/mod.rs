//! EditR for Android and other computers: paired phones read memories and suggest changes
//! through this PC, and other computers (Macs or PCs) read and take copies. The Windows port of
//! `macos/EditR/App/Companion.swift`, speaking the same protocol.
//!
//! Phones connect over TLS 1.3 with a WebSocket on top, on port 47820. Both sides pin each other's
//! key: this PC accepts only devices paired in Settings › Devices (or any device while pairing is
//! open, which may then only ask to pair), and a phone trusts only the key it saw when pairing.
//! The PC's key lives in Windows' key store and the list of devices in EditR's support folder,
//! never in the memory folder. Everything a device reads goes through the engine as the client
//! `device:<id>`, so the access level the owner set filters it like any connected AI.
pub mod devices;
pub mod dnssd;
pub mod identity;
pub mod links;
pub mod net;
pub mod phone;

use crate::engine;
use devices::Device;
use futures_util::{SinkExt, StreamExt};
use identity::Identity;
use rustls::client::danger::HandshakeSignatureValid;
use rustls::pki_types::{CertificateDer, UnixTime};
use rustls::server::danger::{ClientCertVerified, ClientCertVerifier};
use rustls::{DigitallySignedStruct, DistinguishedName, SignatureScheme};
use serde_json::{Map, Value, json};
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, watch};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;

pub const PORT: u16 = 47820;
pub const PROTOCOL: u32 = 1;
/// The largest message either side sends: a batch of notes.
const MAX_MESSAGE: usize = 4 << 20;

/// What the window should hear about.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Notice {
    /// Devices, pairing or the server's state changed: redraw Settings › Devices.
    Changed,
    /// A device changed memories or the Review Queue: refresh.
    Vault,
}

pub type Notify = Arc<dyn Fn(Notice) + Send + Sync>;

/// What the window knows that the server needs: the open vault, the Review Queue's size, each
/// device's access level, and the style phones copy.
#[derive(Clone, Debug, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Context {
    pub vault_id: Option<String>,
    pub vault_name: Option<String>,
    pub proposals: usize,
    pub conflicts: usize,
    /// Access levels by client, as the engine's config has them.
    pub levels: Map<String, Value>,
    /// Whether the notes or the proposals changed since the last sync.
    pub notes_changed: bool,
    pub proposals_changed: bool,
}

pub struct Options {
    pub engine: PathBuf,
    pub support: PathBuf,
    /// The name devices show for this PC.
    pub name: String,
    /// 47820, or 0 for any free port on 127.0.0.1 (tests).
    pub port: u16,
    /// Advertise with DNS-SD (off in tests).
    pub advertise: bool,
    pub notify: Notify,
}

/// The server, owned by the app for its whole run.
pub struct Companion {
    inner: Arc<Inner>,
    runtime: Option<tokio::runtime::Runtime>,
}

pub(crate) struct Inner {
    engine: PathBuf,
    support: PathBuf,
    name: String,
    port: u16,
    advertise: bool,
    notify: Notify,
    handle: tokio::runtime::Handle,
    state: Mutex<State>,
    next_session: AtomicU64,
    pub(crate) links: links::Links,
    /// The app's chats and permission requests, once it has started them.
    bridge: RwLock<Option<Arc<dyn phone::Bridge>>>,
    /// A chat change is waiting to settle before phones hear of it.
    chats_pending: AtomicBool,
}

#[derive(Default)]
struct State {
    enabled: bool,
    listening: bool,
    issue: String,
    identity: Option<Identity>,
    devices: Vec<Device>,
    connected: BTreeSet<String>,
    pairing: Option<Pairing>,
    sessions: HashMap<u64, Session>,
    context: Context,
    style: Value,
    stop: Option<watch::Sender<bool>>,
    bound: u16,
    advert: Option<dnssd::Registration>,
    network: Network,
}

#[derive(Clone, Default, serde::Serialize)]
struct Network {
    addresses: Vec<String>,
    remote: Vec<net::Remote>,
    tailscale: Option<String>,
    /// A connected network Windows treats as public.
    public: Option<String>,
}

/// One open connection. Until it pairs, a new device may only ask to pair.
struct Session {
    fingerprint: String,
    device: Option<String>,
    out: mpsc::UnboundedSender<Out>,
    /// The newest post sent to this session, by chat.
    sent: HashMap<String, u64>,
}

enum Out {
    Text(String),
    Close,
}

struct Pairing {
    code: String,
    expires: Instant,
    /// The same moment for the window's countdown, in milliseconds since 1970.
    expires_at: u64,
    /// Wrong codes so far. Ten close the window, so nobody on the network can keep guessing.
    misses: u32,
    /// A device that gave the right code and waits for the owner to confirm the matching number.
    waiting: Option<Waiting>,
}

#[derive(Clone)]
struct Waiting {
    session: u64,
    request: Value,
    name: String,
    model: String,
    fingerprint: String,
    answer_key: String,
    number: String,
    computer: bool,
}

/// A refusal shown on the device as it is.
type Answer = Result<Value, String>;

impl Companion {
    pub fn new(options: Options) -> Companion {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("editr-companion")
            .enable_all()
            .build()
            .expect("EditR couldn't start its connection threads");
        let devices = devices::load(&options.support, "devices.json");
        let inner = Arc::new(Inner {
            links: links::Links::load(&options.support),
            engine: options.engine,
            support: options.support,
            name: options.name,
            port: options.port,
            advertise: options.advertise,
            notify: options.notify,
            handle: runtime.handle().clone(),
            state: Mutex::new(State {
                devices,
                style: json!({"style": "native", "appearance": "System", "accent": null, "sansHeadings": false}),
                ..State::default()
            }),
            next_session: AtomicU64::new(1),
            bridge: RwLock::new(None),
            chats_pending: AtomicBool::new(false),
        });
        Companion {
            inner,
            runtime: Some(runtime),
        }
    }

    /// Let paired devices connect, or stop.
    pub fn set_enabled(&self, on: bool) {
        self.inner.state.lock().unwrap().enabled = on;
        if on {
            self.inner.start();
        } else {
            self.inner.stop();
        }
        (self.inner.notify)(Notice::Changed);
    }

    pub fn enabled(&self) -> bool {
        self.inner.state.lock().unwrap().enabled
    }

    /// The port the server listens on, once it does.
    pub fn port(&self) -> u16 {
        self.inner.state.lock().unwrap().bound
    }

    /// This PC's key and certificate, loaded (or made) without starting the server.
    pub fn identity(&self) -> Result<Identity, String> {
        self.inner.identity()
    }

    /// The window's view of the vault, and what changed in it.
    pub fn sync(&self, context: Context) {
        let (notes, proposals) = (context.notes_changed, context.proposals_changed);
        self.inner.state.lock().unwrap().context = context;
        if notes {
            self.inner
                .broadcast("vault", |_| Some(json!({"changed": true})));
        }
        if proposals {
            self.inner
                .broadcast("proposals", |_| Some(json!({"changed": true})));
        }
    }

    /// The style phones copy, from the app's settings.
    /// Bloom's seed colour is kept apart from everyone else's accent, as on the Mac 0.6.8.
    pub fn set_style(&self, settings: &Map<String, Value>) {
        let bloom = settings.get("style").and_then(Value::as_str) == Some("bloom");
        let accent = (bloom.then(|| settings.get("bloomRGB")).flatten())
            .or_else(|| settings.get("accentRGB"))
            .and_then(Value::as_i64)
            .filter(|&rgb| rgb >= 0);
        self.inner.state.lock().unwrap().style = json!({
            "style": settings.get("style").and_then(Value::as_str).unwrap_or("native"),
            "appearance": settings.get("appearance").and_then(Value::as_str).unwrap_or("System"),
            "accent": accent,
            "sansHeadings": settings.get("folioSansHeadings").and_then(Value::as_bool).unwrap_or(false),
        });
    }

    /// Look up this PC's addresses, Tailscale's name for it and whether the network is public.
    pub fn refresh_network(&self) {
        self.inner.refresh_network();
    }

    /// Everything Settings › Devices shows.
    pub fn status(&self) -> Value {
        self.inner.status()
    }

    /// Changes or conflicts wait for review, as the window last said: for the tray icon.
    pub fn changes_waiting(&self) -> bool {
        let state = self.inner.state.lock().unwrap();
        state.context.proposals + state.context.conflicts > 0
    }

    /// Show a pairing code for five minutes. Turns device connections on.
    pub fn begin_pairing(&self) -> String {
        let code = {
            let mut b = [0u8; 4];
            let _ = ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut b);
            format!("{:08}", u32::from_be_bytes(b) % 100_000_000)
        };
        let expires_at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
            + 300_000;
        {
            let mut state = self.inner.state.lock().unwrap();
            state.enabled = true;
            state.pairing = Some(Pairing {
                code: code.clone(),
                expires: Instant::now() + Duration::from_secs(300),
                expires_at,
                misses: 0,
                waiting: None,
            });
        }
        self.inner.start();
        (self.inner.notify)(Notice::Changed);
        code
    }

    pub fn end_pairing(&self) {
        let waiting = {
            let mut state = self.inner.state.lock().unwrap();
            state.pairing.take().and_then(|p| p.waiting)
        };
        if let Some(w) = waiting {
            self.inner
                .fail(w.session, &w.request, "Pairing was cancelled on the PC.");
        }
        (self.inner.notify)(Notice::Changed);
    }

    /// The owner checked the number on both screens and chose Pair.
    pub async fn confirm_pairing(&self) -> Result<(), String> {
        let inner = self.inner.clone();
        self.spawn(async move { inner.confirm_pairing().await })
            .await
    }

    /// Change what a device may do.
    pub fn update(&self, id: &str, changes: Option<String>, approve: Option<bool>) {
        self.inner.update(id, changes, approve, None, None, None);
    }

    /// Change what a phone may do with chats (off, read, post) and AI permission requests (off,
    /// see, answer).
    pub fn set_modes(&self, id: &str, chat: Option<String>, requests: Option<String>) {
        self.inner.update(id, None, None, chat, requests, None);
    }

    pub fn set_computer(&self, id: &str, access: String) {
        self.inner.update(id, None, None, None, None, Some(access));
    }

    pub fn computer_changed(&self) {
        self.inner.broadcast("computer", |d| {
            if d.access() == "off" {
                return None;
            }
            self.inner
                .bridge()
                .ok()?
                .computer("computer.state", &json!({}), d.access())
                .ok()
        });
    }

    /// Hand the server the app's chats and permission requests.
    pub fn set_bridge(&self, bridge: Arc<dyn phone::Bridge>) {
        *self.inner.bridge.write().unwrap() = Some(bridge);
    }

    /// The waiting permission requests changed: tell the phones that may see them.
    pub fn requests_changed(&self) {
        self.inner.requests_changed();
    }

    /// A chat changed: phones hear the list and new posts once changes settle.
    pub fn chats_changed(&self) {
        self.inner.chats_changed();
    }

    /// Set a device's access level.
    pub async fn set_level(&self, id: String, level: String) -> Result<(), String> {
        let inner = self.inner.clone();
        self.spawn(async move { inner.set_level(&id, &level).await })
            .await
    }

    /// Forget a device: it can't connect again until it pairs anew, and it wipes what it kept.
    pub async fn remove(&self, id: String) -> Result<(), String> {
        let inner = self.inner.clone();
        self.spawn(async move {
            inner.remove(&id).await;
            Ok(())
        })
        .await
    }

    // MARK: Other computers

    /// Linked computers, those nearby and the number shown while pairing with one.
    pub fn links_status(&self) -> Value {
        self.inner.links.status(&self.inner.name)
    }

    /// Look for other computers on this network, or stop.
    pub fn browse(&self, on: bool) {
        self.inner.links.browse(on);
    }

    /// Pair with the computer at `host` using the code it shows. Waits until its owner confirms.
    pub async fn link_pair(
        &self,
        host: String,
        name: Option<String>,
        code: String,
    ) -> Result<devices::Link, String> {
        let inner = self.inner.clone();
        self.spawn(async move {
            inner
                .links
                .pair(&inner, &host, name.as_deref(), &code)
                .await
        })
        .await
    }

    pub fn link_forget(&self, id: &str) {
        self.inner.links.forget(&self.inner, id);
    }

    /// One read from a linked computer.
    pub async fn link_call(
        &self,
        id: String,
        method: String,
        params: Value,
    ) -> Result<Value, String> {
        let inner = self.inner.clone();
        self.spawn(async move { inner.links.call(&inner, &id, &method, params, 60).await })
            .await
    }

    /// Every note a linked computer shares with this one, as `{path, raw}`.
    pub async fn link_notes(&self, id: String, cap: Option<String>) -> Result<Vec<Value>, String> {
        let inner = self.inner.clone();
        self.spawn(async move { inner.links.all_notes(&inner, &id, cap.as_deref()).await })
            .await
    }

    /// Let AIs on this PC read a linked computer's memories (`Some(id)`), or stop.
    pub fn link_share(&self, id: Option<&str>, closing: Option<&str>) {
        self.inner.links.share(&self.inner, id, closing);
        (self.inner.notify)(Notice::Changed);
    }

    /// Run on the server's own threads, whatever runtime the caller is on.
    async fn spawn<T: Send + 'static>(
        &self,
        future: impl std::future::Future<Output = Result<T, String>> + Send + 'static,
    ) -> Result<T, String> {
        self.inner
            .handle
            .spawn(future)
            .await
            .map_err(|e| e.to_string())?
    }
}

impl Drop for Companion {
    fn drop(&mut self) {
        self.inner.stop();
        self.inner.links.share(&self.inner, None, None);
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_background();
        }
    }
}

// MARK: Listening

impl Inner {
    pub(crate) fn identity(&self) -> Result<Identity, String> {
        if let Some(identity) = self.state.lock().unwrap().identity.clone() {
            return Ok(identity);
        }
        let identity = Identity::load(&self.support)?;
        self.state.lock().unwrap().identity = Some(identity.clone());
        Ok(identity)
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    fn start(self: &Arc<Self>) {
        if self.state.lock().unwrap().stop.is_some() {
            return;
        }
        let identity = match self.identity() {
            Ok(identity) => identity,
            Err(e) => {
                self.state.lock().unwrap().issue = e;
                (self.notify)(Notice::Changed);
                return;
            }
        };
        let (stop, stopped) = watch::channel(false);
        self.state.lock().unwrap().stop = Some(stop);
        let inner = self.clone();
        self.handle.spawn(async move {
            if let Err(issue) = inner.clone().listen(identity, stopped).await {
                let mut state = inner.state.lock().unwrap();
                state.listening = false;
                state.stop = None;
                state.advert = None;
                state.issue = issue;
                drop(state);
                (inner.notify)(Notice::Changed);
            }
        });
        let inner = self.clone();
        self.handle.spawn_blocking(move || inner.refresh_network());
    }

    fn stop(&self) {
        let mut state = self.state.lock().unwrap();
        if let Some(stop) = state.stop.take() {
            let _ = stop.send(true);
        }
        state.listening = false;
        state.advert = None;
        state.bound = 0;
        for session in state.sessions.values() {
            let _ = session.out.send(Out::Close);
        }
        state.sessions.clear();
        state.connected.clear();
    }

    async fn listen(
        self: Arc<Self>,
        identity: Identity,
        mut stopped: watch::Receiver<bool>,
    ) -> Result<(), String> {
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let algorithms = provider.signature_verification_algorithms;
        let config = rustls::ServerConfig::builder_with_provider(provider)
            .with_protocol_versions(&[&rustls::version::TLS13])
            .map_err(|e| e.to_string())?
            .with_client_cert_verifier(Arc::new(Pinned {
                inner: Arc::downgrade(&self),
                algorithms,
            }))
            .with_cert_resolver(Arc::new(OwnCertificate(identity.certified())));
        let acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(config));
        let busy = |e: std::io::Error| {
            if e.kind() == std::io::ErrorKind::AddrInUse {
                format!(
                    "Phones can't connect: another program is using port {}.",
                    self.port
                )
            } else {
                format!("Phones can't connect: {e}")
            }
        };
        // Any free port (tests) listens on this PC only, so Windows' firewall doesn't ask.
        let all = if self.port == 0 {
            "127.0.0.1"
        } else {
            "0.0.0.0"
        };
        let v4 = TcpListener::bind((all, self.port)).await.map_err(busy)?;
        let port = v4.local_addr().map_err(|e| e.to_string())?.port();
        // IPv6 too, on the same port, where Windows allows it.
        let v6 = if self.port == 0 {
            None
        } else {
            TcpListener::bind(("::", port)).await.ok()
        };
        {
            let mut state = self.state.lock().unwrap();
            state.bound = port;
            state.listening = true;
            state.issue.clear();
            if self.advertise {
                let host = format!("{}.local", self.name.to_lowercase());
                state.advert = dnssd::register(&self.name, &host, port, &identity.fingerprint);
            }
        }
        (self.notify)(Notice::Changed);
        loop {
            let accepted = tokio::select! {
                a = v4.accept() => a,
                a = async {
                    match &v6 {
                        Some(listener) => listener.accept().await,
                        None => std::future::pending().await,
                    }
                } => a,
                _ = stopped.changed() => return Ok(()),
            };
            if let Ok((stream, _)) = accepted {
                let _ = stream.set_nodelay(true);
                self.handle
                    .spawn(self.clone().connection(stream, acceptor.clone()));
            }
        }
    }

    async fn connection(self: Arc<Self>, tcp: TcpStream, acceptor: tokio_rustls::TlsAcceptor) {
        let wait = Duration::from_secs(10);
        let Ok(Ok(tls)) = tokio::time::timeout(wait, acceptor.accept(tcp)).await else {
            return;
        };
        let Some(fingerprint) = tls
            .get_ref()
            .1
            .peer_certificates()
            .and_then(|chain| chain.first())
            .map(|cert| identity::fingerprint(cert))
        else {
            return;
        };
        let config = WebSocketConfig::default()
            .max_message_size(Some(MAX_MESSAGE))
            .max_frame_size(Some(MAX_MESSAGE));
        let Ok(Ok(mut ws)) = tokio::time::timeout(
            wait,
            tokio_tungstenite::accept_async_with_config(tls, Some(config)),
        )
        .await
        else {
            return;
        };
        let (out, mut outgoing) = mpsc::unbounded_channel();
        let id = self.next_session.fetch_add(1, Ordering::SeqCst);
        self.opened(id, fingerprint, out);
        loop {
            tokio::select! {
                message = ws.next() => match message {
                    Some(Ok(Message::Text(text))) => self.clone().request(id, text.as_str()),
                    Some(Ok(Message::Binary(bytes))) => {
                        if let Ok(text) = std::str::from_utf8(&bytes) {
                            self.clone().request(id, text);
                        }
                    }
                    // Send the pong tungstenite queued.
                    Some(Ok(Message::Ping(_))) => { let _ = ws.flush().await; }
                    Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
                    Some(Ok(_)) => {}
                },
                out = outgoing.recv() => match out {
                    Some(Out::Text(text)) => {
                        if ws.send(Message::text(text)).await.is_err() {
                            break;
                        }
                    }
                    Some(Out::Close) | None => {
                        let _ = ws.close(None).await;
                        break;
                    }
                },
            }
        }
        self.closed(id);
    }

    fn opened(&self, id: u64, fingerprint: String, out: mpsc::UnboundedSender<Out>) {
        let mut state = self.state.lock().unwrap();
        let device = state
            .devices
            .iter()
            .find(|d| d.fingerprint == fingerprint)
            .map(|d| d.id.clone());
        if let Some(device) = &device {
            state.connected.insert(device.clone());
            touch(&mut state, device, &self.support);
        }
        state.sessions.insert(
            id,
            Session {
                fingerprint,
                device,
                out,
                sent: HashMap::new(),
            },
        );
        drop(state);
        (self.notify)(Notice::Changed);
    }

    fn closed(&self, id: u64) {
        let mut state = self.state.lock().unwrap();
        if let Some(device) = state.sessions.remove(&id).and_then(|s| s.device)
            && !state
                .sessions
                .values()
                .any(|s| s.device.as_deref() == Some(&device))
        {
            state.connected.remove(&device);
            touch(&mut state, &device, &self.support);
        }
        if let Some(pairing) = &mut state.pairing
            && pairing.waiting.as_ref().is_some_and(|w| w.session == id)
        {
            pairing.waiting = None;
        }
        drop(state);
        (self.notify)(Notice::Changed);
    }

    fn send(&self, session: u64, value: Value) {
        if let Some(s) = self.state.lock().unwrap().sessions.get(&session) {
            let _ = s.out.send(Out::Text(value.to_string()));
        }
    }

    fn reply(&self, session: u64, request: &Value, result: Value) {
        self.send(session, json!({"id": request, "result": result}));
    }

    fn fail(&self, session: u64, request: &Value, message: &str) {
        self.send(session, json!({"id": request, "error": message}));
    }

    /// Send an event to every paired device that may see it.
    fn broadcast(&self, event: &str, data: impl Fn(&Device) -> Option<Value>) {
        let state = self.state.lock().unwrap();
        for session in state.sessions.values() {
            let Some(device) = session
                .device
                .as_ref()
                .and_then(|id| state.devices.iter().find(|d| &d.id == id))
            else {
                continue;
            };
            if let Some(payload) = data(device) {
                let text = json!({"event": event, "data": payload}).to_string();
                let _ = session.out.send(Out::Text(text));
            }
        }
    }

    fn refresh_network(&self) {
        let list = net::interfaces();
        let remote = net::remote(&list);
        let tailscale = if remote.iter().any(|r| r.tailscale) {
            net::tailscale_name()
        } else {
            None
        };
        let network = Network {
            addresses: net::addresses(&self.name, &list, tailscale.as_deref()),
            remote,
            tailscale,
            // Only when the firewall really keeps phones out there: a rule may already allow EditR.
            public: net::public_network().filter(|_| {
                !std::env::current_exe().is_ok_and(|exe| net::public_allows(&exe, self.port))
            }),
        };
        self.state.lock().unwrap().network = network;
        (self.notify)(Notice::Changed);
    }

    fn status(&self) -> Value {
        let state = self.state.lock().unwrap();
        let now = Instant::now();
        let pairing = state.pairing.as_ref().filter(|p| p.expires > now).map(|p| {
            let link = pairing_link(
                &self.name,
                &state.network.addresses,
                state.bound,
                state
                    .identity
                    .as_ref()
                    .map(|i| i.fingerprint.as_str())
                    .unwrap_or(""),
                &p.code,
            );
            json!({
                "code": p.code,
                "expiresAt": p.expires_at,
                "link": link,
                "qr": qr_svg(&link),
                "waiting": p.waiting.as_ref().map(|w| json!({
                    "name": w.name, "model": w.model, "number": w.number, "computer": w.computer,
                })),
            })
        });
        let devices: Vec<Value> = state
            .devices
            .iter()
            .map(|d| {
                let mut v = serde_json::to_value(d).unwrap_or_default();
                v["connected"] = json!(state.connected.contains(&d.id));
                v["level"] = json!(level(&state.context, d));
                v
            })
            .collect();
        json!({
            "enabled": state.enabled,
            "listening": state.listening,
            "issue": state.issue,
            "name": self.name,
            "port": state.bound,
            "fingerprint": state.identity.as_ref().map(|i| i.fingerprint.clone()),
            "devices": devices,
            "pairing": pairing,
            "network": state.network,
        })
    }
}

fn level<'a>(context: &'a Context, device: &Device) -> &'a str {
    context
        .levels
        .get(&device.client())
        .and_then(Value::as_str)
        .unwrap_or("personal")
}

fn touch(state: &mut State, id: &str, support: &std::path::Path) {
    if let Some(d) = state.devices.iter_mut().find(|d| d.id == id) {
        d.last_seen = Some(devices::now());
        let _ = devices::save(support, "devices.json", &state.devices);
    }
}

/// What the pairing QR code holds: where to find this PC, its key, and the code.
fn pairing_link(name: &str, hosts: &[String], port: u16, fingerprint: &str, code: &str) -> String {
    format!(
        "editr://pair?v={PROTOCOL}&n={}&h={}&p={port}&fp={fingerprint}&c={code}&os=windows",
        query(name),
        query(&hosts.join(","))
    )
}

/// Percent-encode a query value, keeping what URLComponents keeps (letters, digits, -._~,:).
fn query(value: &str) -> String {
    let mut out = String::new();
    for b in value.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~,:".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn qr_svg(link: &str) -> String {
    use qrcode::render::svg;
    match qrcode::QrCode::new(link.as_bytes()) {
        Ok(code) => code
            .render::<svg::Color>()
            .min_dimensions(220, 220)
            .quiet_zone(true)
            .dark_color(svg::Color("#000000"))
            .light_color(svg::Color("#ffffff"))
            .build(),
        Err(_) => String::new(),
    }
}

// MARK: TLS

/// Accepts a device paired with this PC, or any device while pairing is open.
#[derive(Debug)]
struct Pinned {
    inner: std::sync::Weak<Inner>,
    algorithms: rustls::crypto::WebPkiSupportedAlgorithms,
}

impl ClientCertVerifier for Pinned {
    fn root_hint_subjects(&self) -> &[DistinguishedName] {
        &[]
    }

    fn verify_client_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _now: UnixTime,
    ) -> Result<ClientCertVerified, rustls::Error> {
        let fingerprint = identity::fingerprint(end_entity);
        let allowed = self.inner.upgrade().is_some_and(|inner| {
            let state = inner.state.lock().unwrap();
            state.devices.iter().any(|d| d.fingerprint == fingerprint)
                || state
                    .pairing
                    .as_ref()
                    .is_some_and(|p| p.expires > Instant::now())
        });
        if allowed {
            Ok(ClientCertVerified::assertion())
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
struct OwnCertificate(Arc<rustls::sign::CertifiedKey>);

impl rustls::server::ResolvesServerCert for OwnCertificate {
    fn resolve(
        &self,
        _hello: rustls::server::ClientHello<'_>,
    ) -> Option<Arc<rustls::sign::CertifiedKey>> {
        Some(self.0.clone())
    }
}

// MARK: Requests

impl Inner {
    fn request(self: Arc<Self>, session: u64, text: &str) {
        let Ok(request) = serde_json::from_str::<Value>(text) else {
            return;
        };
        let Some(method) = request["method"].as_str().map(str::to_string) else {
            return;
        };
        let id = request.get("id").cloned().unwrap_or(Value::Null);
        let params = match request.get("params") {
            Some(Value::Object(p)) => Value::Object(p.clone()),
            _ => json!({}),
        };
        let device = {
            let state = self.state.lock().unwrap();
            state
                .sessions
                .get(&session)
                .and_then(|s| s.device.as_ref())
                .and_then(|id| state.devices.iter().find(|d| &d.id == id))
                .cloned()
        };
        let Some(device) = device else {
            if method == "pair" {
                self.pair(session, &id, &params);
            } else {
                self.fail(session, &id, "This phone isn't paired with this PC.");
            }
            return;
        };
        let cap = params["cap"]
            .as_str()
            .filter(|c| ["normal", "personal", "private"].contains(c))
            .map(str::to_string);
        let inner = self.clone();
        self.handle.spawn(async move {
            match inner
                .answer(&method, &params, &device, cap.as_deref(), session)
                .await
            {
                Ok(result) => inner.reply(session, &id, result),
                Err(message) => inner.fail(session, &id, &message),
            }
        });
    }

    fn guard(&self) -> Vec<String> {
        match &self.state.lock().unwrap().context.vault_id {
            Some(id) => vec!["--vault-id".into(), id.clone()],
            None => Vec::new(),
        }
    }

    /// One engine command, on a thread of its own.
    pub(crate) async fn run(&self, args: Vec<String>, input: Option<String>) -> Answer {
        let engine = self.engine.clone();
        tokio::task::spawn_blocking(move || engine::run(&engine, &args, input.as_deref()))
            .await
            .map_err(|e| e.to_string())?
    }

    /// An engine command as the device: filtered by its access level, or lower when another
    /// computer asked on behalf of one of its AIs (`cap`).
    async fn as_device(
        &self,
        args: &[&str],
        device: &Device,
        cap: Option<&str>,
        input: Option<String>,
    ) -> Answer {
        let mut all: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        all.extend(["--_client".into(), device.client()]);
        if let Some(cap) = cap {
            all.extend(["--_cap".into(), cap.into()]);
        }
        all.extend(self.guard());
        self.run(all, input).await
    }

    async fn answer(
        self: &Arc<Self>,
        method: &str,
        p: &Value,
        device: &Device,
        cap: Option<&str>,
        session: u64,
    ) -> Answer {
        if let Some(answer) = self.phone(method, p, device, session).await {
            return answer;
        }
        let text = |key: &str| p[key].as_str().map(str::to_string);
        match method {
            "hello" => {
                // The phone sends the name its owner gave it, such as "Galaxy S23"; keep the list current.
                if let Some(name) = text("name").map(|n| n.trim().to_string())
                    && !name.is_empty()
                    && name != device.name
                {
                    let mut state = self.state.lock().unwrap();
                    if let Some(d) = state.devices.iter_mut().find(|d| d.id == device.id) {
                        d.name = name.chars().take(60).collect();
                        let _ = devices::save(&self.support, "devices.json", &state.devices);
                    }
                    drop(state);
                    (self.notify)(Notice::Changed);
                }
                // Every address the phone may use, so it learns new ones, such as Tailscale's.
                let me = self.clone();
                let _ = tokio::task::spawn_blocking(move || me.refresh_network()).await;
                let state = self.state.lock().unwrap();
                let current = state
                    .devices
                    .iter()
                    .find(|d| d.id == device.id)
                    .unwrap_or(device);
                Ok(json!({
                    // Phones call this computer a PC because of `platform`; `mac` is its name.
                    "protocol": PROTOCOL, "mac": self.name, "platform": "windows", "vault": state.context.vault_name,
                    "device": devices::settings(current, Some(level(&state.context, current))),
                    "style": state.style, "addresses": state.network.addresses,
                }))
            }
            "home" => {
                let notes = self
                    .as_device(&["notes", "list"], device, cap, None)
                    .await?;
                let mut counts = Map::new();
                for note in notes.as_array().into_iter().flatten() {
                    if let Some(t) = note["type"].as_str() {
                        let n = counts.get(t).and_then(Value::as_u64).unwrap_or(0);
                        counts.insert(t.into(), json!(n + 1));
                    }
                }
                let context = self.state.lock().unwrap().context.clone();
                let (requests, chats) = self.counts(device);
                Ok(json!({
                    "notes": counts, "proposals": context.proposals, "conflicts": context.conflicts,
                    "requests": requests, "chats": chats, "vault": context.vault_name,
                }))
            }
            "snapshot" => {
                // Home and Atlas in one engine run: notes, map, links and sections, plus counts.
                let mut snap = self.as_device(&["snapshot"], device, cap, None).await?;
                if let Value::Object(o) = &mut snap {
                    let context = self.state.lock().unwrap().context.clone();
                    o.insert("proposals".into(), json!(context.proposals));
                    o.insert("conflicts".into(), json!(context.conflicts));
                    let (requests, chats) = self.counts(device);
                    o.insert("requests".into(), json!(requests));
                    o.insert("chats".into(), json!(chats));
                    o.insert("vault".into(), json!(context.vault_name));
                }
                Ok(snap)
            }
            "notes.batch" => {
                let paths: Vec<Value> = p["paths"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|v| v.is_string())
                    .take(200)
                    .cloned()
                    .collect();
                if paths.is_empty() {
                    return Ok(json!([]));
                }
                let list = Value::Array(paths).to_string();
                self.as_device(&["notes", "read-many", "--paths", &list], device, cap, None)
                    .await
            }
            "notes.list" => {
                let mut args = vec!["notes", "list"];
                let kind = text("type");
                if let Some(t) = &kind {
                    args.extend(["--type", t]);
                }
                self.as_device(&args, device, cap, None).await
            }
            "notes.read" => {
                let path = text("path").ok_or("Choose a note.")?;
                let section = text("section");
                let mut args = vec!["notes", "read", "--path", &path];
                if let Some(s) = &section {
                    args.extend(["--section", s]);
                }
                self.as_device(&args, device, cap, None).await
            }
            "search" => {
                let query = text("query").unwrap_or_default();
                if query.is_empty() {
                    return Ok(json!([]));
                }
                let limit = p["limit"].as_i64().unwrap_or(30).clamp(1, 30).to_string();
                let kind = text("note_type");
                let mut args = vec!["search", "--query", &query, "--limit", &limit];
                if let Some(t) = &kind {
                    args.extend(["--note_type", t]);
                }
                self.as_device(&args, device, cap, None).await
            }
            "map" => self.as_device(&["map", "read"], device, cap, None).await,
            "atlas" => {
                // Links and topic sections for the phone's Atlas views, filtered to what it may see.
                let links = self
                    .as_device(&["atlas", "links"], device, cap, None)
                    .await?;
                let sections = self
                    .as_device(&["atlas", "sections"], device, cap, None)
                    .await?;
                Ok(json!({"links": links, "sections": sections}))
            }
            "memory.add" => {
                if device.changes == "read" {
                    return Err("This phone can read memories only. Change that on your PC in Settings › Devices.".into());
                }
                let claim = text("claim")
                    .map(|c| c.trim().to_string())
                    .unwrap_or_default();
                if claim.is_empty() {
                    return Err("Write the memory first.".into());
                }
                let fact = json!([{
                    "category": p.get("category").cloned().unwrap_or(json!("knowledge")),
                    "topic": p.get("topic").cloned().unwrap_or(json!("")),
                    "claim": claim,
                }])
                .to_string();
                self.write(
                    device,
                    &[
                        "reconcile",
                        "--source-ai",
                        "phone",
                        "--facts",
                        &fact,
                        "--review",
                        "true",
                    ],
                    None,
                )
                .await
            }
            "note.edit" => {
                if device.changes == "read" {
                    return Err("This phone can read memories only.".into());
                }
                let (Some(path), Some(content)) = (text("path"), text("content")) else {
                    return Err("Nothing to save.".into());
                };
                let reason = format!("Edited on {}", device.name);
                let base = text("base");
                let mut args = vec![
                    "upsert",
                    "--target-path",
                    &path,
                    "--source-ai",
                    "phone",
                    "--reason",
                    &reason,
                    "--review",
                    "true",
                ];
                if let Some(b) = &base {
                    args.extend(["--base-sha256", b]);
                }
                args.push("--content-stdin");
                self.write(device, &args, Some(content)).await
            }
            "proposals.list" => {
                let all = self
                    .as_device(&["proposals", "list"], device, cap, None)
                    .await?;
                let shown: Vec<Value> = all
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|p| device.approve || p["source_ai"] == "phone")
                    .cloned()
                    .collect();
                Ok(Value::Array(shown))
            }
            "proposals.review" => {
                if !device.approve {
                    return Err("Approving from this phone is off. Turn it on in Settings › Devices on your PC.".into());
                }
                let (Some(id), Some(approve)) = (text("id"), p["approve"].as_bool()) else {
                    return Err("Choose a change.".into());
                };
                let mut args: Vec<String> = vec![
                    "proposals".into(),
                    if approve { "approve" } else { "reject" }.into(),
                    "--id".into(),
                    id,
                ];
                args.extend(self.guard());
                let result = self.run(args, None).await;
                (self.notify)(Notice::Vault);
                result
            }
            "saved.list" => {
                if device.chat == "off" {
                    return Ok(json!([]));
                }
                let mut args = vec!["chats".to_string(), "list".to_string()];
                args.extend(self.guard());
                self.run(args, None).await
            }
            "saved.read" => {
                let id = text("id")
                    .filter(|_| device.chat != "off")
                    .ok_or("Choose a chat.")?;
                let mut args = vec![
                    "chats".to_string(),
                    "read".to_string(),
                    "--id".to_string(),
                    id,
                ];
                args.extend(self.guard());
                self.run(args, None).await
            }
            _ => Err(format!(
                "This version of EditR on your PC doesn't know “{method}”. Update EditR on your PC."
            )),
        }
    }

    /// Run a device's change: staged for review, and applied at once for a device with full access.
    async fn write(&self, device: &Device, args: &[&str], input: Option<String>) -> Answer {
        let ids = |list: &Value| -> Vec<(String, String)> {
            list.as_array()
                .into_iter()
                .flatten()
                .filter_map(|p| {
                    let id = p["proposal_id"].as_str().or(p["id"].as_str())?;
                    Some((
                        id.to_string(),
                        p["source_ai"].as_str().unwrap_or("").to_string(),
                    ))
                })
                .collect()
        };
        let list = || {
            let mut a = vec!["proposals".to_string(), "list".to_string()];
            a.extend(self.guard());
            a
        };
        let full = device.changes == "full";
        let before: BTreeSet<String> = if full {
            ids(&self.run(list(), None).await?)
                .into_iter()
                .map(|(id, _)| id)
                .collect()
        } else {
            BTreeSet::new()
        };
        let mut result = self.as_device(args, device, None, input).await?;
        if full {
            let mine: Vec<String> = ids(&self.run(list(), None).await?)
                .into_iter()
                .filter(|(id, source)| !before.contains(id) && source == "phone")
                .map(|(id, _)| id)
                .collect();
            for id in &mine {
                let mut a = vec![
                    "proposals".to_string(),
                    "approve".to_string(),
                    "--id".to_string(),
                    id.clone(),
                ];
                a.extend(self.guard());
                self.run(a, None).await?;
            }
            if let Value::Object(o) = &mut result {
                o.insert("applied".into(), json!(mine.len()));
            }
        }
        (self.notify)(Notice::Vault);
        Ok(result)
    }
}

// MARK: Pairing

impl Inner {
    fn pair(&self, session: u64, request: &Value, p: &Value) {
        let mut state = self.state.lock().unwrap();
        let fingerprint = match state.sessions.get(&session) {
            Some(s) => s.fingerprint.clone(),
            None => return,
        };
        let own = state
            .identity
            .as_ref()
            .map(|i| i.fingerprint.clone())
            .unwrap_or_default();
        let Some(pairing) = state
            .pairing
            .as_mut()
            .filter(|p| p.expires > Instant::now())
        else {
            drop(state);
            return self.fail(session, request, "Pairing isn't open. On the computer you're connecting to, open Settings › Devices and choose Pair a Phone or Computer.");
        };
        let code: String = p["code"]
            .as_str()
            .unwrap_or("")
            .chars()
            .filter(char::is_ascii_digit)
            .collect();
        if code != pairing.code {
            pairing.misses += 1;
            let closed = pairing.misses >= 10;
            if closed {
                state.pairing = None;
            }
            drop(state);
            (self.notify)(Notice::Changed);
            return self.fail(
                session,
                request,
                if closed {
                    "Too many wrong codes. On the PC, choose Pair a Phone or Computer again."
                } else {
                    "That code doesn't match the one on your PC."
                },
            );
        }
        let answer_key = p["answerKey"].as_str().unwrap_or("").to_string();
        let valid = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, &answer_key)
            .is_ok_and(|k| k.len() == 65);
        if !valid {
            drop(state);
            return self.fail(session, request, "This device didn't send an answer key.");
        }
        if pairing.waiting.is_some() {
            drop(state);
            return self.fail(
                session,
                request,
                "Another device is pairing. Try again in a moment.",
            );
        }
        let computer = p["kind"].as_str() == Some("mac");
        let fallback = if computer {
            "Computer"
        } else {
            "Android phone"
        };
        pairing.waiting = Some(Waiting {
            session,
            request: request.clone(),
            name: p["name"]
                .as_str()
                .unwrap_or(fallback)
                .chars()
                .take(60)
                .collect(),
            model: p["model"].as_str().unwrap_or("").chars().take(60).collect(),
            number: identity::pairing_number(&own, &fingerprint),
            fingerprint,
            answer_key,
            computer,
        });
        drop(state);
        (self.notify)(Notice::Changed);
    }

    async fn confirm_pairing(&self) -> Result<(), String> {
        let (waiting, device) = {
            let mut state = self.state.lock().unwrap();
            let Some(waiting) = state.pairing.as_ref().and_then(|p| p.waiting.clone()) else {
                return Err("No device is waiting to pair.".into());
            };
            if !state.sessions.contains_key(&waiting.session) {
                return Err("The device stopped pairing.".into());
            }
            state
                .devices
                .retain(|d| d.fingerprint != waiting.fingerprint);
            let mut device = Device {
                id: devices::uuid(),
                name: waiting.name.clone(),
                model: waiting.model.clone(),
                fingerprint: waiting.fingerprint.clone(),
                answer_key: waiting.answer_key.clone(),
                paired: devices::now(),
                last_seen: Some(devices::now()),
                changes: "suggest".into(),
                approve: false,
                chat: "post".into(),
                requests: "answer".into(),
                computer: "off".into(),
                kind: None,
            };
            if waiting.computer {
                // Another computer reads and takes copies; it changes nothing here, chats or
                // answers requests.
                device.kind = Some("mac".into());
                device.changes = "read".into();
                device.chat = "off".into();
                device.requests = "off".into();
            }
            state.devices.push(device.clone());
            devices::save(&self.support, "devices.json", &state.devices)?;
            (waiting, device)
        };
        // A new device sees normal and personal memories until the owner says otherwise, and gets
        // notes as saved, whatever detail level AIs get.
        let client = device.client();
        let _ = self
            .run(
                vec![
                    "access".into(),
                    "set".into(),
                    "--client".into(),
                    client.clone(),
                    "--level".into(),
                    "personal".into(),
                ],
                None,
            )
            .await;
        let _ = self
            .run(
                vec![
                    "detail".into(),
                    "set".into(),
                    "--client".into(),
                    client,
                    "--level".into(),
                    "standard".into(),
                ],
                None,
            )
            .await;
        {
            let mut state = self.state.lock().unwrap();
            if let Some(s) = state.sessions.get_mut(&waiting.session) {
                s.device = Some(device.id.clone());
            }
            state.connected.insert(device.id.clone());
            state.pairing = None;
            state
                .context
                .levels
                .insert(device.client(), json!("personal"));
        }
        self.reply(
            waiting.session,
            &waiting.request,
            json!({"paired": true, "device": devices::settings(&device, Some("personal")), "mac": self.name, "platform": "windows"}),
        );
        (self.notify)(Notice::Vault);
        (self.notify)(Notice::Changed);
        Ok(())
    }

    // MARK: Owner's settings

    fn update(
        &self,
        id: &str,
        changes: Option<String>,
        approve: Option<bool>,
        chat: Option<String>,
        requests: Option<String>,
        computer: Option<String>,
    ) {
        {
            let mut state = self.state.lock().unwrap();
            let Some(d) = state.devices.iter_mut().find(|d| d.id == id) else {
                return;
            };
            if let Some(c) = changes.filter(|c| ["read", "suggest", "full"].contains(&c.as_str())) {
                d.changes = c;
            }
            if let Some(a) = approve {
                d.approve = a;
            }
            // Another computer neither chats nor answers requests.
            if !d.is_computer() {
                if let Some(c) = chat.filter(|c| ["off", "read", "post"].contains(&c.as_str())) {
                    d.chat = c;
                }
                if let Some(r) = requests.filter(|r| ["off", "see", "answer"].contains(&r.as_str()))
                {
                    d.requests = r;
                }
                if let Some(mode) = computer {
                    d.computer = mode;
                }
                d.computer = d.access().into();
            }
            let _ = devices::save(&self.support, "devices.json", &state.devices);
        }
        self.send_settings(id);
        self.broadcast("requests", |d| (d.id == id).then(|| self.requests_for(d)));
        (self.notify)(Notice::Changed);
    }

    fn send_settings(&self, id: &str) {
        let context = self.state.lock().unwrap().context.clone();
        self.broadcast("device", |d| {
            (d.id == id).then(|| devices::settings(d, Some(level(&context, d))))
        });
    }

    async fn set_level(&self, id: &str, level: &str) -> Result<(), String> {
        if !["normal", "personal", "private"].contains(&level) {
            return Err("Choose Normal, Personal or Private.".into());
        }
        let client = format!("device:{id}");
        self.run(
            vec![
                "access".into(),
                "set".into(),
                "--client".into(),
                client.clone(),
                "--level".into(),
                level.into(),
            ],
            None,
        )
        .await?;
        self.state
            .lock()
            .unwrap()
            .context
            .levels
            .insert(client, json!(level));
        self.send_settings(id);
        self.broadcast("vault", |_| Some(json!({"changed": true})));
        (self.notify)(Notice::Vault);
        (self.notify)(Notice::Changed);
        Ok(())
    }

    async fn remove(&self, id: &str) {
        self.broadcast("revoked", |d| {
            (d.id == id).then(|| json!({"reason": "Removed on the PC"}))
        });
        {
            let mut state = self.state.lock().unwrap();
            for session in state.sessions.values() {
                if session.device.as_deref() == Some(id) {
                    let _ = session.out.send(Out::Close);
                }
            }
            state.devices.retain(|d| d.id != id);
            state.connected.remove(id);
            let _ = devices::save(&self.support, "devices.json", &state.devices);
        }
        let _ = self
            .run(
                vec![
                    "access".into(),
                    "remove".into(),
                    "--client".into(),
                    format!("device:{id}"),
                ],
                None,
            )
            .await;
        (self.notify)(Notice::Vault);
        (self.notify)(Notice::Changed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pairing_link_carries_what_the_phone_needs() {
        let link = pairing_link(
            "DESKTOP 1",
            &["desktop-1.local".into(), "192.168.1.20".into()],
            47820,
            "abcd",
            "01234567",
        );
        assert_eq!(
            link,
            "editr://pair?v=1&n=DESKTOP%201&h=desktop-1.local,192.168.1.20&p=47820&fp=abcd&c=01234567&os=windows"
        );
        assert!(qr_svg(&link).starts_with("<?xml"));
    }
}
